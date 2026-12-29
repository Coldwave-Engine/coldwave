//! Reading an entity's physics components into what a body is made from, and saying
//! what is wrong with them.

use frost_core::{ComponentId, Entity, Handle, Value, World};

use crate::error::{PhysicsError, Problem};
use crate::ffi::{Form, Kind};

/// The components this crate reads and writes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ids {
    pub(crate) transform: ComponentId,
    pub(crate) rotation: ComponentId,
    pub(crate) body: ComponentId,
    pub(crate) collider: ComponentId,
    pub(crate) mover: ComponentId,
    pub(crate) tiles: ComponentId,
    pub(crate) joint: ComponentId,
    /// Where a body is and how it moves, read and written for every body each step:
    /// resolved once, so no step compares a field's name.
    pub(crate) pose: Pose,
}

/// The six fields of a body's place and motion, resolved.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pose {
    pub(crate) x: Handle,
    pub(crate) y: Handle,
    pub(crate) angle: Handle,
    pub(crate) vx: Handle,
    pub(crate) vy: Handle,
    pub(crate) spin: Handle,
}

/// A number field of an entity, resolved, or 0 when it has none.
pub(crate) fn number(world: &World, entity: Entity, field: Handle) -> f32 {
    match world.value(entity, field) {
        Some(Value::F32(number)) => number,
        _ => 0.0,
    }
}

/// One number of an entity's component, or 0 when it has none.
pub(crate) fn num(world: &World, entity: Entity, component: ComponentId, field: &str) -> f32 {
    let row = world.row(entity, component);
    world.column_f32(component, field).zip(row).map_or(0.0, |(column, row)| column.at(row))
}

pub(crate) fn whole(world: &World, entity: Entity, component: ComponentId, field: &str) -> i32 {
    let row = world.row(entity, component);
    world.column_i32(component, field).zip(row).map_or(0, |(column, row)| column.at(row))
}

pub(crate) fn flag(world: &World, entity: Entity, component: ComponentId, field: &str) -> bool {
    let row = world.row(entity, component);
    world.column_bool(component, field).zip(row).is_some_and(|(column, row)| column.at(row))
}

pub(crate) fn text<'w>(world: &'w World, entity: Entity, component: ComponentId, field: &str) -> &'w str {
    let row = world.row(entity, component);
    world.column_str(component, field).zip(row).map_or("", |(column, row)| column[row].as_str())
}

/// How an entity is scaled in the world along x, y and z: its own scale (in 2D its
/// `Scale`, in 3D its `Transform`'s `sx`, `sy`, `sz`) times that of each parent that has
/// a `Transform`, as [`World::place`] composes them. A collider's shape is its written
/// size times this.
pub(crate) fn scale(world: &World, entity: Entity, transform: ComponentId) -> [f32; 3] {
    let parented = world
        .component(frost_core::PARENT)
        .is_some_and(|parent| world.len(parent) > 0 && world.has(entity, parent));
    if parented {
        return world.place(entity).map_or([1.0; 3], |place| place.scale.map(|side| side as f32));
    }
    let own = |component: ComponentId, field: &str| {
        let row = world.row(entity, component);
        world.column_f32(component, field).zip(row).map_or(1.0, |(column, row)| column.at(row))
    };
    if world.field(transform, "sx").is_some() {
        return [own(transform, "sx"), own(transform, "sy"), own(transform, "sz")];
    }
    match world.component("Scale").filter(|scale| world.has(entity, *scale)) {
        Some(scale) => [own(scale, "x"), own(scale, "y"), 1.0],
        None => [1.0; 3],
    }
}

/// Whether two sides of a scale are alike in size: a round shape needs them so. A
/// product of parents' scales may differ in its last bits.
fn alike(a: f32, b: f32) -> bool {
    (a.abs() - b.abs()).abs() <= 1e-4 * a.abs().max(b.abs())
}

/// Refuses a scale the shape cannot take, in a 2D game (`flat`) or a 3D one. No shape
/// takes a side that is 0 or not a number; below 0 mirrors, and a box, a round shape and
/// a polygon can be mirrored. A circle, a sphere and a capsule need every side alike, a
/// cylinder its x and z; a box and a polygon take any. A tilemap's sides must be above 0.
pub(crate) fn fits(shape: &str, flat: bool, scale: [f32; 3]) -> Result<(), Problem> {
    let [x, y, z] = scale;
    let (shape, even) = match (shape, flat) {
        ("circle", true) => ("circle", alike(x, y)),
        ("capsule", true) => ("capsule", alike(x, y)),
        ("polygon", true) => ("polygon", true),
        ("tilemap", true) => ("tilemap", x > 0.0 && y > 0.0),
        ("sphere", false) => ("sphere", alike(x, y) && alike(x, z)),
        ("capsule", false) => ("capsule", alike(x, y) && alike(x, z)),
        ("cylinder", false) => ("cylinder", alike(x, z)),
        ("mesh", false) => ("mesh", true),
        ("hull", false) => ("hull", true),
        _ => ("box", true),
    };
    match even && scale.iter().all(|side| side.is_finite() && *side != 0.0) {
        true => Ok(()),
        false => Err(Problem::Scale { shape, flat, scale }),
    }
}

/// The first thing of the world, by slot, whose collider cannot take its scale: what a
/// step would refuse (`E0471`), found without making a body, for whoever is about to
/// change a scale.
pub fn unscalable(world: &World) -> Option<PhysicsError> {
    let transform = world.component("Transform")?;
    let flat = world.field(transform, "sx").is_none();
    let mut found: Option<(Entity, Problem)> = None;
    let mut look = |entity: Entity, shape: &str| {
        let wrong = fits(shape, flat, scale(world, entity, transform)).err();
        if let Some(problem) =
            wrong.filter(|_| found.as_ref().is_none_or(|(first, _)| entity.index() < first.index()))
        {
            found = Some((entity, problem));
        }
    };
    if let Some(collider) = world.component("Collider") {
        for entity in world.entities(collider) {
            look(entity, text(world, entity, collider, "shape"));
        }
    }
    if let Some(tiles) = world.component("TileCollider") {
        for entity in world.entities(tiles) {
            look(entity, "tilemap");
        }
    }
    found.map(|(entity, problem)| about(world, entity, problem))
}

/// The entity as an error names it: its name, or its id as the protocol writes one.
pub(crate) fn called(world: &World, entity: Entity) -> String {
    match world.name_of(entity) {
        Some(name) => name.to_owned(),
        None => format!("e{}.{}", entity.index(), entity.generation()),
    }
}

/// What an entity is in the simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Static,
    Kinematic,
    Dynamic,
    /// A character moved by `mover.rs`; its body only marks where it is.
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

/// The four shapes a collider can have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outline {
    Box,
    Circle,
    Capsule,
    Polygon,
}

/// Everything about an entity's `Body` and `Collider` that its Box2D body is made from.
/// When any of it changes, the body is made again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Made {
    pub(crate) role: Role,
    pub(crate) outline: Outline,
    /// The size as written times the thing's scale in the world.
    pub(crate) w: f32,
    pub(crate) h: f32,
    /// What a polygon's corners are multiplied by, across and up: the thing's scale in
    /// the world, mirrored where it is below 0. `[1, 1]` for the other shapes, which are
    /// the same mirrored and have it in `w` and `h`.
    pub(crate) stretch: [f32; 2],
    /// A hash of `Collider.points`, so that the text is only read again when it changed.
    pub(crate) points: u64,
    pub(crate) sensor: bool,
    /// Whether, as a sensor, it reports static colliders too.
    pub(crate) senses_all: bool,
    pub(crate) one_way: bool,
    pub(crate) layer: u16,
    pub(crate) mask: u16,
    pub(crate) friction: f32,
    pub(crate) bounce: f32,
    pub(crate) density: f32,
    /// How fast its surface runs, clockwise round it, in units a second: a belt.
    pub(crate) surface: f32,
    pub(crate) gravity: f32,
    pub(crate) damping: f32,
    pub(crate) fixed: bool,
    pub(crate) bullet: bool,
}

fn fnv(text: &str) -> u64 {
    text.bytes()
        .fold(0xCBF2_9CE4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3))
}

/// A `layer` or `mask` field as sixteen bits.
pub(crate) fn layers(field: &'static str, found: i32, least: i32) -> Result<u16, Problem> {
    match u16::try_from(found) {
        Ok(bits) if found >= least => Ok(bits),
        _ => Err(Problem::Layer { field, found }),
    }
}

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

/// The words `Body.kind` holds, in 2D and in 3D.
pub(crate) const ROLES: [&str; 3] = ["dynamic", "kinematic", "static"];
/// The words a 2D `Collider.shape` holds.
pub(crate) const SHAPES: [&str; 4] = ["box", "circle", "capsule", "polygon"];
/// The words `Collider.senses` holds, in 2D and in 3D.
pub(crate) const SENSES: [&str; 2] = ["moving", "all"];

/// Reads an entity that has a `Collider`.
pub(crate) fn made(world: &World, ids: &Ids, entity: Entity) -> Result<Made, Problem> {
    let scale = scale(world, entity, ids.transform);
    let c = ids.collider;
    let outline = match text(world, entity, c, "shape") {
        "box" => Outline::Box,
        "circle" => Outline::Circle,
        "capsule" => Outline::Capsule,
        "polygon" => Outline::Polygon,
        other => return Err(Problem::Shape(other.to_owned())),
    };
    let (w, h) = (num(world, entity, c, "w"), num(world, entity, c, "h"));
    if outline != Outline::Polygon {
        size("Collider.w", w)?;
    }
    if matches!(outline, Outline::Box | Outline::Capsule) {
        size("Collider.h", h)?;
    }
    fits(text(world, entity, c, "shape"), true, scale)?;
    let [across, up, _] = scale;
    // A round shape is scaled by one number, so a capsule as tall as wide stays so.
    let (w, h, stretch) = match outline {
        Outline::Polygon => (w, h, [across, up]),
        Outline::Box => (w * across.abs(), h * up.abs(), [1.0; 2]),
        Outline::Circle | Outline::Capsule => (w * across.abs(), h * across.abs(), [1.0; 2]),
    };
    let (has_body, has_mover) = (world.has(entity, ids.body), world.has(entity, ids.mover));
    let role = match (has_mover, has_body) {
        (true, true) => return Err(Problem::Mover("and a `Body`")),
        (true, false) if outline != Outline::Capsule || h <= w => {
            return Err(Problem::Mover("whose collider is not an upright capsule"))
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
    Ok(Made {
        role,
        outline,
        w,
        h,
        stretch,
        points: fnv(text(world, entity, c, "points")),
        sensor: flag(world, entity, c, "sensor"),
        senses_all: match text(world, entity, c, "senses") {
            "moving" => false,
            "all" => true,
            other => return Err(Problem::Senses(other.to_owned())),
        },
        one_way: flag(world, entity, c, "one_way"),
        layer: layers("Collider.layer", whole(world, entity, c, "layer"), 1)?,
        mask: layers("Collider.mask", whole(world, entity, c, "mask"), 0)?,
        friction: amount("Collider.friction", num(world, entity, c, "friction"))?,
        bounce: amount("Collider.bounce", num(world, entity, c, "bounce"))?,
        density: size("Collider.density", num(world, entity, c, "density"))?,
        surface: match num(world, entity, c, "surface") {
            speed if speed.is_finite() => speed,
            _ => return Err(Problem::NotANumber("surface speed")),
        },
        gravity: body("gravity", 1.0),
        damping: amount("Body.damping", body("damping", 0.0))?,
        fixed: has_body && flag(world, entity, ids.body, "fixed"),
        bullet: has_body && flag(world, entity, ids.body, "bullet"),
    })
}

/// The shape of a collider in metres, about its body's centre. `unit` is how many world
/// units a metre is.
pub(crate) fn form(made: &Made, points: &str, unit: f32) -> Result<Form, Problem> {
    let (w, h) = (made.w / unit, made.h / unit);
    Ok(match made.outline {
        Outline::Box => Form::Box(w / 2.0, h / 2.0),
        Outline::Circle => Form::Circle(w / 2.0),
        // As tall as it is wide, a capsule is a circle; Box2D wants two centres apart.
        Outline::Capsule if h == w => Form::Circle(w / 2.0),
        Outline::Capsule if h > w => Form::Capsule([0.0, -(h - w) / 2.0, 0.0, (h - w) / 2.0, w / 2.0]),
        Outline::Capsule => Form::Capsule([-(w - h) / 2.0, 0.0, (w - h) / 2.0, 0.0, h / 2.0]),
        Outline::Polygon => {
            let mut numbers = Vec::new();
            for corner in points.split_whitespace() {
                let pair = corner
                    .split_once(',')
                    .and_then(|(x, y)| x.parse::<f32>().ok().zip(y.parse::<f32>().ok()));
                match pair {
                    Some((x, y)) if x.is_finite() && y.is_finite() => {
                        numbers.extend([x * made.stretch[0] / unit, y * made.stretch[1] / unit]);
                    }
                    _ => return Err(Problem::Polygon(format!("\"{corner}\" is not a corner"))),
                }
            }
            match numbers.len() / 2 {
                3..=8 => {}
                count => return Err(Problem::Polygon(format!("it has {count} corners"))),
            }
            if let Some(corner) = dent(&numbers) {
                let at = points.split_whitespace().nth(corner).unwrap_or_default();
                return Err(Problem::Polygon(format!(
                    "it is not convex: at the corner {at} the outline turns the other way. A shape with a dent is made of convex pieces, each a collider on an entity of its own, welded with a `Joint` when they are one body"
                )));
            }
            Form::Polygon(numbers)
        }
    })
}

/// The first corner at which an outline, given as `x, y` pairs in order, turns against
/// the way it goes round; or the last, when it goes round more than once. `None` for a
/// convex outline in either direction. Corners in one line are left to Box2D to refuse.
fn dent(numbers: &[f32]) -> Option<usize> {
    let count = numbers.len() / 2;
    let at = |corner: usize| (numbers[2 * (corner % count)], numbers[2 * (corner % count) + 1]);
    let (mut way, mut turned) = (0.0f32, 0.0f32);
    for corner in 0..count {
        let (before, here, after) = (at(corner + count - 1), at(corner), at(corner + 1));
        let (ax, ay, bx, by) = (here.0 - before.0, here.1 - before.1, after.0 - here.0, after.1 - here.1);
        let cross = ax * by - ay * bx;
        if cross * way < 0.0 {
            return Some(corner);
        }
        if way == 0.0 {
            way = cross;
        }
        turned += frost_core::math::atan2(f64::from(cross), f64::from(ax * bx + ay * by)) as f32;
    }
    // Once round is a full turn; a star's outline turns two or more.
    (turned.abs() > 1.5 * std::f32::consts::TAU).then_some(count - 1)
}

/// Wraps a problem with the entity it is about.
pub(crate) fn about(world: &World, entity: Entity, problem: Problem) -> PhysicsError {
    PhysicsError { entity: called(world, entity), problem }
}

impl frost_core::bytes::Bytes for Role {
    fn put(&self, w: &mut frost_core::bytes::Writer) {
        w.put(&(*self as u8));
    }
    fn take(r: &mut frost_core::bytes::Reader<'_>) -> Result<Self, frost_core::bytes::BytesError> {
        Ok(match r.take::<u8>()? {
            0 => Role::Static,
            1 => Role::Kinematic,
            2 => Role::Dynamic,
            3 => Role::Mover,
            n => return Err(frost_core::bytes::BytesError(format!("{n} is no kind of body"))),
        })
    }
}

impl frost_core::bytes::Bytes for Outline {
    fn put(&self, w: &mut frost_core::bytes::Writer) {
        w.put(&(*self as u8));
    }
    fn take(r: &mut frost_core::bytes::Reader<'_>) -> Result<Self, frost_core::bytes::BytesError> {
        Ok(match r.take::<u8>()? {
            0 => Outline::Box,
            1 => Outline::Circle,
            2 => Outline::Capsule,
            3 => Outline::Polygon,
            n => return Err(frost_core::bytes::BytesError(format!("{n} is no outline"))),
        })
    }
}

frost_core::bytes_struct!(Made {
    role,
    outline,
    w,
    h,
    stretch,
    points,
    sensor,
    senses_all,
    one_way,
    layer,
    mask,
    friction,
    bounce,
    density,
    surface,
    gravity,
    damping,
    fixed,
    bullet
});
