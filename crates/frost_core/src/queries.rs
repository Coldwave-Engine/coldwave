//! Questions about where things are, asked without knowing who answers them. The script
//! host asks; the physics subsystem answers. Neither depends on the other: both know
//! this trait.

use crate::world::{Entity, World};

/// The name the world keeps the physics' pause under ([`crate::World::set_state`]): true
/// while the simulation holds. A script sets it and the physics reads it, and being kept
/// in the world it is in every snapshot and in the checksum.
pub const PHYSICS_PAUSED: &str = "physics.paused";

/// The name the world keeps the frame's background colour under, as a script set it
/// (`frame.background`): the colour behind everything from then on, `0xRRGGBB`. Kept in
/// the world, so a snapshot and the checksum have it; a game that never sets it keeps
/// the project's `[window] background` and the checksum it had.
pub const FRAME_BACKGROUND: &str = "frame.background";

/// The name the world keeps a request under for the interface to give a node the focus
/// ([`ask_focus`]). The interface takes it at its next pass, which is in the same step
/// for a script, and leaves `false` there.
pub const UI_FOCUS: &str = "ui.focus";

/// Asks the interface to give `entity` the focus. A script or a client asks; the
/// interface answers, and neither depends on the other.
pub fn ask_focus(world: &mut crate::World, entity: Entity) {
    let part = |at: f64, number: u32| (crate::DataKey::Number(at), crate::Data::Number(f64::from(number)));
    let asked = vec![part(0.0, entity.index()), part(1.0, entity.generation())];
    world.set_state(UI_FOCUS, crate::Data::Table(asked.into()));
}

/// Which node has the interface's focus, as the interface keeps it: the interface gives
/// the scripts this when a game has one (`ui.focused()`), so neither names the other and
/// a player with no interface carries neither its state's name nor this.
pub trait Focused {
    /// The node with the focus, while it lives; none when nothing has it.
    fn focused(&self, world: &crate::World) -> Option<Entity>;
}

/// What a ray, or a box that was moved, met first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    /// The entity whose collider the ray met.
    pub entity: Entity,
    /// Where it met it, in world units.
    pub x: f32,
    /// Where it met it, in world units.
    pub y: f32,
    /// The surface's direction there, pointing back at the ray: a unit vector.
    pub nx: f32,
    /// The surface's direction there, pointing back at the ray: a unit vector.
    pub ny: f32,
    /// How far along the ray the point is, or how much of its move the box made: 0 at
    /// the start, 1 at the end.
    pub fraction: f32,
}

/// Where a ray met a collider in a 3D game, as [`Queries::ray3d`] answers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit3d {
    /// The entity whose collider the ray met.
    pub entity: Entity,
    /// Where it met it, in world units: x, y, z.
    pub at: [f32; 3],
    /// The surface's direction there, pointing back at the ray: a unit vector.
    pub normal: [f32; 3],
    /// How far along the ray the point is: 0 at the start, 1 at the end.
    pub fraction: f32,
}

/// The unturned shape a 3D question moves ([`Queries::cast3d`]) or places
/// ([`Queries::overlap3d`]), sized as a `Collider` of that shape is: by its `w`, `h` and `d`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Probe3d {
    /// A box `w` wide, `h` tall and `d` deep.
    #[default]
    Box,
    /// A ball `w` across; `h` and `d` are not read.
    Sphere,
    /// A capsule standing up, `w` across and `h` tall from end to end (a ball when it is
    /// no taller than wide); `d` is not read.
    Capsule,
}

impl Probe3d {
    /// The shape a `Collider.shape` word names, of the three a question takes.
    pub fn named(word: &str) -> Option<Self> {
        match word {
            "box" => Some(Probe3d::Box),
            "sphere" => Some(Probe3d::Sphere),
            "capsule" => Some(Probe3d::Capsule),
            _ => None,
        }
    }
}

/// How heavy a dynamic body is in a 3D game, where its weight is, and how hard it is to
/// turn, as [`Queries::mass3d`] answers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mass3d {
    /// Its mass: its colliders' volume in cubic metres times their density.
    pub mass: f32,
    /// Its centre of mass, in world units.
    pub at: [f32; 3],
    /// How a turn's push about its centre becomes turning speed: the inverse of its
    /// inertia in the world's axes, row by row, in radians a second for a push of mass
    /// times world units squared a second.
    pub turning: [f32; 9],
}

/// One wheel of a 3D game's `Vehicle`, as [`Queries::wheels3d`] answers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel3d {
    /// Its middle, in world units.
    pub at: [f32; 3],
    /// How it is turned, a quaternion (x, y, z, w): the car's turn, then its steering,
    /// then its rolling, for a wheel shaped in the car's own frame with its axle along x.
    pub turn: [f32; 4],
    /// Whether it is on something.
    pub touching: bool,
}

/// A 3D game's joint as the last step left it, as [`Queries::joint3d`] answers: read
/// from Jolt's own state, the same bits on every machine and after a snapshot is put back.
#[cfg(feature = "physics3d")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointState3d {
    /// Its kind, as `Joint.kind` names it.
    pub kind: &'static str,
    /// Where it is: a hinge's turn in degrees from how it was made, as Jolt measures it
    /// about its axis (-180 to 180, or for a hinge that turns all the way round its whole
    /// turns since it was made added), or how far a slider has slid along its line, in
    /// world units. 0 for the other kinds.
    pub at: f64,
    /// How fast `at` changes, a second.
    pub rate: f32,
    /// The turning force (a hinge) or force (a slider) its motor gave in the step, in the
    /// units of `Joint.power`.
    pub effort: f32,
    /// -1 when the limits held it at `min` in the step, 1 at `max`, otherwise 0.
    pub limit: i8,
    /// The force with which it held the body it holds at its point in the step, in the
    /// world's axes, a mass times world units a second squared: a hinge's, a ball's and a
    /// weld's; 0 for a slider and a distance joint.
    pub force: [f32; 3],
}

/// How heavy a dynamic body is, and where its weight is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mass {
    /// Its mass: its colliders' area times their density, the area counted in squares
    /// of the physics' own unit (32 world units a side by default).
    pub mass: f32,
    /// How hard it is to turn about its centre: its mass times the square of a length
    /// in world units.
    pub turning: f32,
    /// Its centre of mass, in world units.
    pub x: f32,
    /// Its centre of mass, in world units.
    pub y: f32,
}

/// What can be asked about the colliders of a world. Layers are bits: `mask` holds the
/// layers that are looked at, and a collider on none of them is not seen.
///
/// The answers are as of the last physics step: an entity a script moved since then is
/// still where that step left it. `ignore` is an entity whose own colliders a question
/// passes over: the one that asks, so that a ray from inside it does not meet it.
pub trait Queries {
    /// The first solid collider on the line from `from` to `to`. Sensors are not seen.
    fn ray(&self, from: (f32, f32), to: (f32, f32), mask: u32, ignore: Option<Entity>) -> Option<RayHit>;

    /// The first solid collider a box with this centre, width and height meets when it
    /// is moved by `along`: where they touch, the surface's direction there, and how
    /// much of the move it made before touching (0 when it touches where it starts).
    /// Sensors are not seen.
    fn cast(
        &self,
        centre: (f32, f32),
        size: (f32, f32),
        along: (f32, f32),
        mask: u32,
        ignore: Option<Entity>,
    ) -> Option<RayHit>;

    /// The entities with a solid collider that touches the box with this centre, width
    /// and height, each once, in the order of their slots. Sensors are not seen.
    fn overlap(&self, centre: (f32, f32), size: (f32, f32), mask: u32, ignore: Option<Entity>)
        -> Vec<Entity>;

    /// What a mover stood on at the end of the last step: the entity whose collider is
    /// the ground under its feet. None for one in the air, and for what is not a mover.
    fn ground(&self, mover: Entity) -> Option<Entity>;

    /// The mass of an entity's body when it is a dynamic one that has mass. None for
    /// every other entity.
    fn mass(&self, entity: Entity) -> Option<Mass>;

    /// In a 3D game, the first solid collider on the line from `from` to `to`, x, y and
    /// z each. Sensors are not seen; a collider the line starts inside is met at fraction
    /// 0, as in 2D. Of two met at the same point, the same one every run. None from a 2D
    /// simulation.
    fn ray3d(&self, from: [f32; 3], to: [f32; 3], mask: u32, ignore: Option<Entity>) -> Option<RayHit3d> {
        let _ = (from, to, mask, ignore);
        None
    }

    /// In a 3D game, the first solid collider the unturned `shape` centred on `centre`,
    /// `size` across (`w`, `h`, `d` as a `Collider` of that shape reads them), meets when moved
    /// by `along`: where they touch, the surface's direction there, and how much of the move it
    /// made first (0 when it touches one where it starts). Sensors are not seen. None from a
    /// 2D simulation.
    fn cast3d(
        &self,
        shape: Probe3d,
        centre: [f32; 3],
        size: [f32; 3],
        along: [f32; 3],
        mask: u32,
        ignore: Option<Entity>,
    ) -> Option<RayHit3d> {
        let _ = (shape, centre, size, along, mask, ignore);
        None
    }

    /// In a 3D game, the entities with a solid collider that touches the unturned `shape`
    /// centred on `centre`, `size` across (as for [`Queries::cast3d`]), each once, in the order
    /// of their slots. Sensors are not seen. None from a 2D simulation.
    fn overlap3d(
        &self,
        shape: Probe3d,
        centre: [f32; 3],
        size: [f32; 3],
        mask: u32,
        ignore: Option<Entity>,
    ) -> Vec<Entity> {
        let _ = (shape, centre, size, mask, ignore);
        Vec::new()
    }

    /// In a 3D game, the mass of an entity's body when it is a dynamic one. None for every
    /// other entity, and from a 2D simulation.
    fn mass3d(&self, entity: Entity) -> Option<Mass3d> {
        let _ = entity;
        None
    }

    /// In a 3D game, the four wheels of an entity's `Vehicle` as the last step left them:
    /// front left, front right, back left, back right. None for every other entity, and
    /// from a 2D simulation.
    fn wheels3d(&self, entity: Entity) -> Option<[Wheel3d; 4]> {
        let _ = entity;
        None
    }

    /// In a 3D game, an entity's joint as the last step left it. None for an entity with
    /// no joint made, and from a 2D simulation.
    #[cfg(feature = "physics3d")]
    fn joint3d(&self, entity: Entity) -> Option<JointState3d> {
        let _ = entity;
        None
    }

    /// Whether a 3D game's paths are found ([`crate::nav_ask`]): its simulation was built
    /// with 3D navigation and was given the project's `[navigation]`. False from a 2D
    /// simulation, whose paths need neither.
    fn paths3d(&self) -> bool {
        false
    }
}

/// The ground under a point, as [`Grounds::at`] answers.
#[derive(Clone, Debug, PartialEq)]
pub struct GroundAt {
    /// The thing whose `Ground` is there.
    pub entity: Entity,
    /// The surface's y there, in the world.
    pub height: f64,
    /// Its normal there, one long and up.
    pub normal: [f32; 3],
    /// Each of the ground's picture layers' weight there, in its order.
    pub layers: Vec<f32>,
}

/// What can be asked about a 3D world's grounds: the one answer the protocol's
/// `ground.at` and a script's give.
pub trait Grounds {
    /// Of the things with a `Ground` whose field is under `x`, `z`, the lowest slot's
    /// surface there; None where no ground is.
    fn at(&self, world: &World, x: f64, z: f64) -> Option<GroundAt>;
}

/// Text metrics supplied by the renderer, independent of its graphics device.
pub trait TextMeasure {
    /// Width and height in design units. Empty style uses the built-in font; an unknown style is None.
    fn measure(&self, text: &str, style: &str) -> Option<(f32, f32)>;
}
