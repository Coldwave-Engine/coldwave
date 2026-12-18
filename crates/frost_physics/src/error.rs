//! What can be wrong with a body, a collider or a mover. Codes are stable: `E11xx` is
//! this crate's range, and `E0471` (a scale a collider cannot take) is found here and
//! numbered with `frost_remote`'s.

use std::fmt;

/// Why an entity could not be given its place in the simulation. The step that found
/// it stops; the entity has no body until the mistake is mended.
#[derive(Clone, Debug, PartialEq)]
pub struct PhysicsError {
    /// The entity, as the protocol writes it: its name, or `eINDEX.GENERATION`.
    pub entity: String,
    /// What is wrong.
    pub problem: Problem,
}

/// The kinds of mistake.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// `Body.kind` is not one of the three kinds.
    Kind(String),
    /// `Collider.shape` is not one of the four shapes.
    Shape(String),
    /// `Collider.points` does not describe a polygon.
    Polygon(String),
    /// A size is zero, negative or not a number.
    Size {
        /// The field, as `Component.field`.
        field: &'static str,
        /// What it holds.
        found: f32,
    },
    /// A `layer` or a `mask` is outside 0 to 65535, or a `layer` is 0.
    Layer {
        /// The field, as `Component.field`.
        field: &'static str,
        /// What it holds.
        found: i32,
    },
    /// A `Mover` whose collider is not an upright capsule, or that has a `Body` too.
    Mover(&'static str),
    /// A `TileCollider` with no `Tilemap` beside it, or with a `Collider` too.
    Tiles(&'static str),
    /// The entity's place, turn or speed is not a number.
    NotANumber(&'static str),
    /// `Joint.kind` is not one of the five joints.
    Joint(String),
    /// A `Joint` whose `from` or `to` is nothing it can hold.
    Joined(String),
    /// `Collider.senses` is not one of the two words.
    Senses(String),
    /// `Collider.shape` is not one of the shapes of 3D physics.
    Shape3d(String),
    /// A `Collider` of shape "ground" that cannot be one: what is wrong.
    Ground(&'static str),
    /// A `Collider` of shape "mesh" or "hull" (the first) that cannot be one: what is wrong.
    Model(&'static str, &'static str),
    /// `Joint.kind` is not one of the kinds of 3D physics.
    Joint3d(String),
    /// The simulation holds as many bodies as it has room for.
    Room(u32),
    /// Jolt exhausted contact storage; the bits name manifolds, pairs and constraints.
    Capacity(u32),
    /// A collider on a thing whose scale in the world (its own times its parents') its
    /// shape cannot take.
    Scale {
        /// The shape, as `Collider.shape` names it, or "tilemap" for a `TileCollider`.
        shape: &'static str,
        /// Whether the game is 2D.
        flat: bool,
        /// The scale along x, y and z.
        scale: [f32; 3],
    },
}

impl PhysicsError {
    /// The stable code.
    pub fn code(&self) -> &'static str {
        match self.problem {
            Problem::Kind(_) => "E1101",
            Problem::Shape(_) => "E1102",
            Problem::Polygon(_) => "E1103",
            Problem::Size { .. } => "E1104",
            Problem::Layer { .. } => "E1105",
            Problem::Mover(_) => "E1106",
            Problem::Tiles(_) => "E1107",
            Problem::NotANumber(_) => "E1108",
            Problem::Joint(_) => "E1110",
            Problem::Joined(_) => "E1111",
            Problem::Senses(_) => "E1113",
            Problem::Shape3d(_) | Problem::Ground(_) | Problem::Model(..) => "E1102",
            Problem::Joint3d(_) => "E1110",
            Problem::Room(_) => "E1116",
            Problem::Capacity(_) => "E1117",
            // Numbered with `frost_remote`'s, whose loader and `world.set` refuse it.
            Problem::Scale { .. } => "E0471",
        }
    }
}

impl fmt::Display for PhysicsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (code, entity) = (self.code(), &self.entity);
        match &self.problem {
            Problem::Kind(found) => write!(
                f,
                "{code}: entity {entity} has a `Body` of kind \"{found}\". A kind is \"dynamic\" (moved by forces and contacts), \"kinematic\" (moved by its own velocity, pushed by nothing) or \"static\" (never moves)."
            ),
            Problem::Shape(found) => write!(
                f,
                "{code}: entity {entity} has a `Collider` of shape \"{found}\". A shape is \"box\", \"circle\", \"capsule\" or \"polygon\"."
            ),
            Problem::Polygon(why) => write!(
                f,
                "{code}: the `Collider.points` of entity {entity} make no polygon: {why}. Write three to eight corners as \"x,y x,y x,y\", in order round a convex shape, in units from the entity's `Transform`."
            ),
            Problem::Size { field, found } => write!(
                f,
                "{code}: entity {entity} has `{field}` = {found}, which must be a number above 0."
            ),
            Problem::Layer { field, found } => write!(
                f,
                "{code}: entity {entity} has `{field}` = {found}. Layers are sixteen bits: a `layer` is 1 to 65535 (1, 2, 4, 8, ... for one layer each, or a sum for several) and a `mask` 0 to 65535."
            ),
            Problem::Mover(why) => write!(
                f,
                "{code}: entity {entity} has a `Mover` {why}. A mover needs `Collider = {{ shape = \"capsule\", w = ..., h = ... }}` with `h` larger than `w`, and no `Body`: the engine moves it by `Mover.vx` and `Mover.vy`."
            ),
            Problem::Tiles(why) => write!(
                f,
                "{code}: entity {entity} has a `TileCollider` {why}. Put `TileCollider` on the entity that has the `Tilemap`, and give other shapes to entities of their own."
            ),
            Problem::NotANumber(what) => write!(
                f,
                "{code}: the {what} of entity {entity} is not a number (it is NaN or infinite). A script divided by zero or took the root of a negative number on the way to it."
            ),
            Problem::Joint(found) => write!(
                f,
                "{code}: entity {entity} has a `Joint` of kind \"{found}\". A kind is \"distance\" (a rod, a rope or a spring between two points), \"revolute\" (a hinge), \"prismatic\" (a slider), \"weld\" (stuck together) or \"wheel\" (a wheel on a sprung axle)."
            ),
            Problem::Senses(found) => write!(
                f,
                "{code}: entity {entity} has `Collider.senses` = \"{found}\". A sensor senses \"moving\" (dynamic and kinematic bodies and movers: what can come and go) or \"all\" (those and static colliders and tilemaps)."
            ),
            Problem::Shape3d(found) => write!(
                f,
                "{code}: entity {entity} has a `Collider` of shape \"{found}\". In 3D a shape is \"box\" (`w` by `h` by `d`), \"sphere\" (`w` across), \"capsule\" or \"cylinder\" (each `w` across and `h` tall, standing up), \"ground\" (the height field of its thing's `Ground`), \"mesh\" (the triangles of its thing's `Mesh`) or \"hull\" (their convex hull)."
            ),
            Problem::Ground(why) => write!(
                f,
                "{code}: entity {entity} has a `Collider` of shape \"ground\" {why}. A ground collider is the height field of the thing's own `Ground`, and does not move: no `Body`, or a static one."
            ),
            Problem::Model(shape, why) => write!(
                f,
                "{code}: entity {entity} has a `Collider` of shape \"{shape}\" {why}. A \"mesh\" collider is the triangles of the model its thing's own `Mesh` draws, scaled with it, and moves only as a kinematic body: no `Body`, a static or a kinematic one. A \"hull\" is the convex hull of that model's corners, and any body may have one. A model with no triangle that has an area, or whose corners all lie in one plane, makes neither."
            ),
            Problem::Joint3d(found) => write!(
                f,
                "{code}: entity {entity} has a `Joint` of kind \"{found}\". In 3D a kind is \"distance\" (a rod, a rope or a spring between two points), \"revolute\" (a hinge about `axis_x..z`), \"prismatic\" (a slider along it), \"weld\" (stuck together) or \"ball\" (turning every way about one point)."
            ),
            Problem::Room(most) => write!(
                f,
                "{code}: entity {entity} cannot be given a body: the simulation holds {most} bodies at once, and has that many. Despawn bodies that are done with, or give one entity a body for many things."
            ),
            Problem::Capacity(flags) => write!(
                f,
                "{code}: the 3D simulation ran out of contact storage (Jolt flags {flags}) and could not solve every contact. Spread the bodies out or reduce the number touching at once, then restart the game."
            ),
            Problem::Scale { shape, flat, scale: [x, y, z] } => {
                let none = [x, y, z].iter().any(|side| !side.is_finite() || **side == 0.0);
                let scaled = match flat {
                    true => format!("{x} across and {y} up"),
                    false => format!("{x}, {y} and {z} along x, y and z"),
                };
                let start = format!("{code}: entity {entity} has a ");
                let whose = "in the world (its own scale times its parents')";
                match (none, *shape) {
                    (true, "tilemap") => write!(
                        f,
                        "{start}`TileCollider` and is scaled {scaled} {whose}. A collider follows its thing's scale and cannot be made with no size: scale the thing by a number that is not 0."
                    ),
                    (true, _) => write!(
                        f,
                        "{start}`Collider` and is scaled {scaled} {whose}. A collider follows its thing's scale and cannot be made with no size: scale the thing by a number that is not 0 (below 0 mirrors it), or take its `Collider` off while it is that small."
                    ),
                    (false, "tilemap") => write!(
                        f,
                        "{start}`TileCollider` and is scaled {scaled} {whose}. A tilemap's collider grows with its tiles and is not mirrored: scale it above 0 both ways."
                    ),
                    (false, "cylinder") => write!(
                        f,
                        "{start}`Collider` of shape \"cylinder\" and is scaled {scaled} {whose}. A cylinder stays round only when x and z are scaled alike (y may differ): scale them alike, or make the collider a \"box\", which takes any scale."
                    ),
                    (false, shape) => write!(
                        f,
                        "{start}`Collider` of shape \"{shape}\" and is scaled {scaled} {whose}. A {shape} stays a {shape} only when every axis is scaled alike: scale them alike, make the collider a \"box\", which takes any scale, or put the `Collider` on a thing that is not scaled and what is drawn on a thing under it that is."
                    ),
                }
            }
            Problem::Joined(why) => write!(
                f,
                "{code}: the `Joint` of entity {entity} {why}. A joint joins the entity `Joint.from` names (left empty: the entity the joint is on) to the entity `Joint.to` names (left empty: the world); both need a `Collider`."
            ),
        }
    }
}

impl std::error::Error for PhysicsError {}
