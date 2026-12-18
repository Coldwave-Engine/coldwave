//! Reading an entity's 3D physics components into what a Jolt body is made from, and
//! saying what is wrong with them.

use std::f32::consts::PI;

use frost_core::{ComponentId, Entity, Handle, World};

use crate::error::Problem;
use crate::jolt::{Form, Kind, Stuff};
use crate::read::{fits, flag, layers, num, scale, text, whole};

/// The components this simulation reads and writes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ids {
    pub(crate) transform: ComponentId,
    pub(crate) body: ComponentId,
    pub(crate) collider: ComponentId,
    pub(crate) mover: ComponentId,
    pub(crate) joint: ComponentId,
    pub(crate) vehicle: ComponentId,
    /// What a car does, written for every car each step: `Vehicle.speed`, `revs`, `gear`
    /// and `touching`.
    pub(crate) driven: [Handle; 4],
    /// Where a body is and how it moves, read and written for every body each step:
    /// resolved once, so no step compares a field's name.
    pub(crate) pose: Pose,
}

/// The thirteen fields of a body's place, turn and motion, resolved: `Transform.x`,
/// `Transform.y`, `Transform.z`, `Transform.qx`, `qy`, `qz`, `qw`, then `Body.vx`, `vy`,
/// `vz`, `spin_x`, `spin_y`, `spin_z`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pose(pub(crate) [Handle; 13]);

/// What an entity is in the simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Static,
    Kinematic,
    Dynamic,
    /// A character a script walks (`movers.rs`).
    Mover,
}

impl Role {
    /// The word a client reads for it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Role::Static => "static",
            Role::Kinematic => "kinematic",
            Role::Dynamic => "dynamic",
            Role::Mover => "mover",
        }
    }

    pub(crate) fn kind(self) -> Kind {
        match self {
            Role::Static => Kind::Static,
            Role::Kinematic | Role::Mover => Kind::Kinematic,
            Role::Dynamic => Kind::Dynamic,
        }
    }
}

/// Everything about an entity's `Body` and `Collider` that its Jolt body is made from,
/// in metres. When any of it changes, the body is made again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Made {
    pub(crate) role: Role,
    pub(crate) form: Form,
    pub(crate) stuff: Stuff,
    /// A mover's steepest ground (radians), mass (kilograms) and most force (newtons);
    /// zeros for a body.
    pub(crate) walker: [f32; 3],
}

/// The key of the model a `Mesh.file` names, as [`made`] is asked for it.
pub(crate) type ModelKey<'a> = dyn Fn(&str) -> Option<u64> + 'a;

/// A number that must be above zero.
fn size(field: &'static str, found: f32) -> Result<f32, Problem> {
    match found.is_finite() && found > 0.0 {
        true => Ok(found),
        false => Err(Problem::Size { field, found }),
    }
}

/// A number that must not be negative.
fn amount(field: &'static str, found: f32) -> Result<f32, Problem> {
    match found.is_finite() && found >= 0.0 {
        true => Ok(found),
        false => Err(Problem::Size { field, found }),
    }
}

/// The words a 3D `Collider.shape` holds.
pub(crate) const SHAPES: [&str; 7] = ["box", "sphere", "capsule", "cylinder", "ground", "mesh", "hull"];

/// Reads an entity that has a `Collider`. `unit` is how many world units a metre is, and
/// `pull` how strong gravity is, in metres a second squared.
/// `grounds` are the names of the grounds the space holds, which a collider of shape
/// "ground" is one of by its thing's `Ground.file`, and `models` the key of the model a
/// collider of shape "mesh" or "hull" is made of, by its thing's `Mesh.file`.
pub(crate) fn made(
    world: &World,
    ids: &Ids,
    entity: Entity,
    (unit, pull): (f32, f32),
    (grounds, models): (&[&str], &ModelKey<'_>),
) -> Result<Made, Problem> {
    let c = ids.collider;
    let shape = text(world, entity, c, "shape");
    let (w, h, d) = (num(world, entity, c, "w"), num(world, entity, c, "h"), num(world, entity, c, "d"));
    // The size as written times the thing's scale in the world; below 0 mirrors, and
    // each of these shapes is the same mirrored.
    let scale = scale(world, entity, ids.transform);
    let [sx, sy, sz] = scale.map(f32::abs);
    if matches!(shape, "box" | "sphere" | "capsule" | "cylinder") {
        fits(shape, false, scale)?;
    }
    let form = match shape {
        "box" => Form::Box([
            size("Collider.w", w)? * sx / unit / 2.0,
            size("Collider.h", h)? * sy / unit / 2.0,
            size("Collider.d", d)? * sz / unit / 2.0,
        ]),
        "sphere" => Form::Sphere(size("Collider.w", w)? * sx / unit / 2.0),
        // As tall as it is wide or less, a capsule is a ball.
        "capsule" if size("Collider.h", h)? <= size("Collider.w", w)? => Form::Sphere(w * sx / unit / 2.0),
        "capsule" => Form::Capsule(w * sx / unit / 2.0, (h - w) * sx / unit / 2.0),
        "cylinder" => {
            Form::Cylinder(size("Collider.w", w)? * sx / unit / 2.0, size("Collider.h", h)? * sy / unit / 2.0)
        }
        "ground" => {
            let part = world.component("Ground").filter(|part| world.has(entity, *part));
            let part = part.ok_or(Problem::Ground("and no `Ground`"))?;
            let file = match world.get(entity, part, "file") {
                Ok(frost_core::Value::Str(file)) => file,
                _ => return Err(Problem::Ground("and no `Ground`")),
            };
            let at = grounds.iter().position(|known| *known == file);
            Form::Ground(at.ok_or(Problem::Ground("whose `Ground` names no ground the game loaded"))? as u32)
        }
        "mesh" | "hull" => {
            let shape = if shape == "mesh" { "mesh" } else { "hull" };
            fits(shape, false, scale)?;
            let part = world.component("Mesh").filter(|part| world.has(entity, *part));
            let file = match part.map(|part| world.get(entity, part, "file")) {
                Some(Ok(frost_core::Value::Str(file))) => file,
                _ => return Err(Problem::Model(shape, "and no `Mesh`")),
            };
            let key = models(&file);
            let key = key.ok_or(Problem::Model(
                shape,
                "whose `Mesh` names no model the game loaded and no mesh a script built",
            ))?;
            // The model's corners are kept in metres; its scale is the thing's, and mirrors.
            match shape {
                "mesh" => Form::Mesh(key, scale),
                _ => Form::Hull(key, scale),
            }
        }
        other => return Err(Problem::Shape3d(other.to_owned())),
    };
    if matches!(form, Form::Mesh(..))
        && (world.has(entity, ids.mover)
            || (world.has(entity, ids.body) && text(world, entity, ids.body, "kind") == "dynamic"))
    {
        return Err(Problem::Model("mesh", "on a dynamic body"));
    }
    if matches!(form, Form::Ground(_))
        && (world.has(entity, ids.mover)
            || (world.has(entity, ids.body) && text(world, entity, ids.body, "kind") != "static"))
    {
        return Err(Problem::Ground("that moves"));
    }
    let (has_body, has_mover) = (world.has(entity, ids.body), world.has(entity, ids.mover));
    let role = match (has_mover, has_body) {
        (true, true) => return Err(Problem::Mover("and a `Body`")),
        (true, false) if !matches!(form, Form::Capsule(..)) => {
            return Err(Problem::Mover("whose collider is not an upright capsule taller than wide"))
        }
        (true, false) if flag(world, entity, ids.mover, "drop") => {
            return Err(Problem::Mover(
                "with `drop` true, and a 3D game has no one-way platforms to drop through yet",
            ))
        }
        (true, false) => Role::Mover,
        (false, false) => Role::Static,
        (false, true) => match text(world, entity, ids.body, "kind") {
            "dynamic" => Role::Dynamic,
            "kinematic" => Role::Kinematic,
            "static" => Role::Static,
            other => return Err(Problem::Kind(other.to_owned())),
        },
    };
    let body = |field: &str, without: f32| match has_body {
        true => num(world, entity, ids.body, field),
        false => without,
    };
    let stuff = Stuff {
        friction: amount("Collider.friction", num(world, entity, c, "friction"))?,
        bounce: amount("Collider.bounce", num(world, entity, c, "bounce"))?,
        density: size("Collider.density", num(world, entity, c, "density"))?,
        gravity: match body("gravity", 1.0) {
            pull if pull.is_finite() => pull,
            _ => return Err(Problem::NotANumber("gravity")),
        },
        damping: amount("Body.damping", body("damping", 0.0))?,
        fixed: has_body && flag(world, entity, ids.body, "fixed"),
        bullet: has_body && flag(world, entity, ids.body, "bullet"),
        sensor: flag(world, entity, c, "sensor"),
        senses_all: match text(world, entity, c, "senses") {
            "moving" => false,
            "all" => true,
            other => return Err(Problem::Senses(other.to_owned())),
        },
        layer: layers("Collider.layer", whole(world, entity, c, "layer"), 1)?,
        mask: layers("Collider.mask", whole(world, entity, c, "mask"), 0)?,
    };
    let walker = match (role, form) {
        (Role::Mover, Form::Capsule(radius, half)) => {
            let m = ids.mover;
            let slope = num(world, entity, m, "slope");
            if !(slope.is_finite() && (0.0..90.0).contains(&slope)) {
                return Err(Problem::Size { field: "Mover.slope", found: slope });
            }
            // Densities, as in 2D: what its capsule weighs at `mass`, and at `push` 1 the
            // force that shoves a body of its own size and density over the ground.
            let volume = PI * radius * radius * (2.0 * half + 4.0 / 3.0 * radius);
            let mass = amount("Mover.mass", num(world, entity, m, "mass"))? * volume;
            let push = amount("Mover.push", num(world, entity, m, "push"))? * volume * pull;
            [slope.to_radians(), mass, push]
        }
        _ => [0.0; 3],
    };
    Ok(Made { role, form, stuff, walker })
}

/// The `Mesh.file` of a thing whose collider is of shape "mesh" or "hull": the model or the
/// script's mesh it is made of. None for any other.
pub(crate) fn model_file<'w>(world: &'w World, ids: &Ids, entity: Entity) -> Option<&'w str> {
    if !matches!(text(world, entity, ids.collider, "shape"), "mesh" | "hull") {
        return None;
    }
    let part = world.component("Mesh").filter(|part| world.has(entity, *part))?;
    let row = world.row(entity, part)?;
    world.column_str(part, "file")?.get(row).map(String::as_str)
}
