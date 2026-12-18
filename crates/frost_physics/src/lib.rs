//! `frost_physics` is layer 3 of Coldwave: 2D rigid bodies, colliders, a character mover
//! and questions about what is where, on Box2D.
//!
//! A game describes its physics with five components on its entities (`Body`,
//! `Collider`, `TileCollider`, `Mover`, `Joint`), and a [`Physics`] keeps one Box2D world equal to
//! them: [`Physics::step`] makes and removes bodies as the components come and go, moves
//! everything by one fixed step, writes the result back into `Transform`, `Rotation` and
//! `Body`, and sends what began and stopped touching as world events. Scripts ask
//! [`Physics::queries`] what a ray meets and what a box touches.
//!
//! # The same on every machine
//!
//! The simulation is single-threaded, steps by the fixed step it is given, and visits
//! entities in the order of their slots. Box2D is built with `-ffp-contract=off` and
//! calls no mathematics from the machine's C library, so the same game gives the same
//! bits on an Apple arm64 machine and in both web builds (a test holds them equal). Every
//! number that says where a body is and how it moves is written into the world's
//! components after each step, so [`frost_core::World::checksum`] covers it.
//!
//! What is not in the world: Box2D's own memory (which contacts it has warmed up, which
//! bodies sleep). It follows from the steps that were run, so a game replayed from its
//! start gets it back exactly. A world put back by assigning a clone does not bring it
//! back: take a [`Snapshot`] with the clone and [`Physics::restore`] it with the world,
//! and the game goes on bit for bit as it did. Without one the bodies are set to the
//! components and go on from there.
//!
//! # The reference
//!
//! What follows is [`REFERENCE`]: the components, the events and the script calls as a
//! game's author reads them.
//!
#![doc = include_str!("../reference.md")]
//!
//! # Box2D
//!
//! Box2D's source is in `box2d/` (see `box2d/VENDORED` for the release and what is
//! kept), compiled by `build.rs`. None of its types leave this crate: `shim.c` is the
//! only code that includes its headers, and `ffi.rs` the only Rust that calls `shim.c`.
//!
//! # Jolt
//!
//! 3D physics is [`Physics3d`], on Jolt, built with the `3d` feature only. Its source is
//! in `jolt/` (see `jolt/VENDORED`); `jolt.cpp` is the only code that includes its
//! headers, and `jolt.rs` the only Rust that calls `jolt.cpp`.
//!
//! # Recast and Detour
//!
//! Paths in 3D are found on a mesh Recast bakes and Detour searches, built with the
//! `nav3d` feature only. Their source is in `recast/` (see `recast/VENDORED`);
//! `recast.cpp` is the only code that includes their headers, and `recast.rs` the only
//! Rust that calls `recast.cpp`.

mod error;
mod ffi;
mod joints;
#[cfg(feature = "3d")]
mod jolt;
mod mover;
mod nav;
#[cfg(any(feature = "workers", feature = "3d"))]
mod pooled;
mod read;
#[cfg(feature = "nav3d")]
mod recast;
mod sim;
#[cfg(feature = "3d")]
mod sim3d;
#[cfg(feature = "3d")]
mod space;
mod tiles;

use std::cell::RefCell;
use std::rc::Rc;

use frost_core::{Entity, Mass, Queries, RayHit, Schema, Value, World, WorldError};

pub use error::{PhysicsError, Problem};
/// How many 2D physics worlds (Box2D's) one program holds at once: what `build.rs` gives
/// Box2D, which is more in a program with the `workers` feature (tools: `frost sim`).
pub const MOST_WORLDS_2D: usize = if cfg!(feature = "workers") { 16384 } else { 128 };
#[cfg(feature = "nav3d")]
pub use nav::deep::{NavBaked, NavSettings3d};
pub use nav::NavSettings;
pub use read::unscalable;
#[cfg(feature = "3d")]
pub use space::{Joint3d, Physics3d, Settings3d, Shape3d, Snapshot3d, Unfit, Vehicle3d, Wires3d};

/// Makes the simulations made from now on step on `count` threads (1 to 16): the
/// calling one and `count - 1` of the program's workers (`frost_platform::workers`, which
/// Box2D's worlds and Jolt's spaces share). 1, the
/// default, is one thread. The results are the same bits on any number: what changes is
/// how long a step of many bodies takes. A program sets it once, before it loads a game;
/// a simulation keeps the number it was made with. In 3D this overrides `Settings3d::threads`.
/// Box2D's worlds take more than one only with the `workers` feature, which `frost` has
/// (`FROST_PHYSICS_WORKERS`): without it, in an exported player's build and a web page's,
/// a 2D world steps on one thread whatever is asked, as that variable's help says; a game
/// cannot ask for workers, so nothing a game maker writes is ignored.
pub fn set_workers(count: usize) {
    ffi::set_workers(count);
    #[cfg(feature = "3d")]
    space::WORKERS.store(count.clamp(1, 16) as u32, std::sync::atomic::Ordering::Relaxed);
}

/// How many threads a simulation made now steps with.
pub fn workers() -> usize {
    ffi::workers()
}

/// How many parts of steps the simulations of this program have handed to the shared
/// threads so far (Box2D's parts and Jolt's jobs): 0 while every one steps on one thread.
pub fn parts_handed() -> usize {
    ffi::handed()
}

/// The components, events and script calls as a game's author reads them, in Markdown.
/// `frost reference` prints it with the script host's and the renderer's.
pub const REFERENCE: &str = include_str!("../reference.md");

/// What a project sets about its physics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// What pulls on dynamic bodies, in world units a second squared.
    pub gravity: (f32, f32),
    /// How many world units are a metre. Box2D is tuned for things between a tenth of a
    /// metre and ten metres across.
    pub unit: f32,
    /// How many smaller steps the solver takes inside one fixed step. More is stiffer
    /// and slower.
    pub substeps: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { gravity: (0.0, -980.0), unit: 32.0, substeps: 4 }
    }
}

/// One collider's shape as it is now, for an editor to draw over the game. In world
/// units.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// The entity it belongs to.
    pub entity: Entity,
    /// What moves it: `"static"`, `"kinematic"`, `"dynamic"` or `"mover"`.
    pub body: &'static str,
    /// One point is a circle's centre, two with a radius are a capsule's centres, and
    /// more are the corners of an outline.
    pub points: Vec<(f32, f32)>,
    /// The radius around the points: a circle's, a capsule's, or 0.
    pub radius: f32,
    /// Whether the last point joins the first.
    pub closed: bool,
    /// Whether it is a sensor.
    pub sensor: bool,
    /// Whether it is a one-way platform.
    pub one_way: bool,
}

/// One joint as it is now, for an editor to draw. In world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    /// The entity that has the `Joint`.
    pub entity: Entity,
    /// `"distance"`, `"revolute"`, `"prismatic"`, `"weld"` or `"wheel"`.
    pub kind: &'static str,
    /// The point it holds on what it is joined to.
    pub a: (f32, f32),
    /// The point it holds on its own entity.
    pub b: (f32, f32),
}

/// One point where two colliders touch now. In world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    /// The two entities.
    pub a: Entity,
    /// The two entities.
    pub b: Entity,
    /// The point.
    pub x: f32,
    /// The point.
    pub y: f32,
    /// The direction from `a` to `b` there: a unit vector.
    pub nx: f32,
    /// The direction from `a` to `b` there: a unit vector.
    pub ny: f32,
}

/// One moment of a [`Physics`], taken by [`Physics::snapshot`]. It is good only for the
/// `Physics` it was taken from.
#[derive(Clone, Debug)]
pub struct Snapshot(sim::Kept);

impl Snapshot {
    /// About how many bytes it takes to keep.
    pub fn bytes(&self) -> usize {
        self.0.bytes()
    }

    /// Writes the snapshot as bytes: Box2D's image as it is, and this crate's records.
    pub fn write_into(&self, w: &mut frost_core::bytes::Writer) {
        w.put(&self.0);
    }

    /// Reads a snapshot written by [`Snapshot::write_into`]. Whether it fits a
    /// simulation is for [`Physics::try_restore`] to say.
    pub fn read_from(r: &mut frost_core::bytes::Reader<'_>) -> Result<Self, frost_core::bytes::BytesError> {
        Ok(Snapshot(r.take()?))
    }
}

/// The physics of one world.
pub struct Physics {
    sim: Rc<RefCell<sim::Sim>>,
    /// The navigation, with what stands still as its tiles are baked from it and the
    /// simulation's count of changes ([`sim::Sim::stood`]) when that was last taken in.
    nav: nav::Nav,
    standing: nav::flat::Flat,
    stood: Option<u64>,
}

/// Declares a component, or finds it when another subsystem declared the same one.
fn declare(world: &mut World, schema: Schema) -> Result<frost_core::ComponentId, WorldError> {
    match world.component(schema.name()) {
        Some(known) => Ok(known),
        None => world.declare(schema),
    }
}

impl Physics {
    /// Declares the `Body`, `Collider`, `TileCollider`, `Mover` and `Joint` components and the
    /// four events on `world`. `Transform` and `Rotation` are the renderer's when it
    /// has declared them, and are declared here the same when it has not.
    pub fn new(world: &mut World, settings: Settings) -> Result<Self, WorldError> {
        let number = Value::F32;
        let transform =
            declare(world, Schema::new("Transform").field("x", number(0.0)).field("y", number(0.0)))?;
        let rotation = declare(world, Schema::new("Rotation").field("angle", number(0.0)))?;
        let body = world.declare(
            Schema::new("Body")
                .field("kind", Value::Str("dynamic".to_owned()))
                .words("kind", &read::ROLES)
                .field("vx", number(0.0))
                .field("vy", number(0.0))
                .field("spin", number(0.0))
                .field("gravity", number(1.0))
                .field("damping", number(0.0))
                .field("fixed", Value::Bool(false))
                .field("bullet", Value::Bool(false)),
        )?;
        let collider = world.declare(
            Schema::new("Collider")
                .field("shape", Value::Str("box".to_owned()))
                .words("shape", &read::SHAPES)
                .field("w", number(16.0))
                .field("h", number(16.0))
                .field("points", Value::Str(String::new()))
                .field("sensor", Value::Bool(false))
                .field("senses", Value::Str("moving".to_owned()))
                .words("senses", &read::SENSES)
                .field("one_way", Value::Bool(false))
                .field("layer", Value::I32(1))
                .field("mask", Value::I32(0xffff))
                .field("friction", number(0.6))
                .field("bounce", number(0.0))
                .field("density", number(1.0))
                .field("surface", number(0.0)),
        )?;
        let tiles = world.declare(
            Schema::new("TileCollider")
                .field("solid", Value::Str(String::new()))
                .field("one_way", Value::Str(String::new()))
                .field("layer", Value::I32(1))
                .field("mask", Value::I32(0xffff))
                .field("friction", number(0.6))
                .field("bounce", number(0.0)),
        )?;
        let mover = world.declare(
            Schema::new("Mover")
                .field("vx", number(0.0))
                .field("vy", number(0.0))
                .field("grounded", Value::Bool(false))
                .field("crushed", Value::Bool(false))
                .field("slope", number(50.0))
                .field("step", number(0.0))
                .field("air", number(0.0))
                .field("push", number(1.0))
                .field("mass", number(1.0))
                .field("drop", Value::Bool(false)),
        )?;
        let joint = world.declare(
            Schema::new("Joint")
                .field("kind", Value::Str("revolute".to_owned()))
                .words("kind", &joints::KINDS)
                .entity("from", "")
                .entity("to", "")
                .field("x", number(0.0))
                .field("y", number(0.0))
                .field("to_x", number(0.0))
                .field("to_y", number(0.0))
                .field("angle", number(0.0))
                .field("length", number(0.0))
                .field("limit", Value::Bool(false))
                .field("min", number(0.0))
                .field("max", number(0.0))
                .field("speed", number(0.0))
                .field("power", number(0.0))
                .field("spring", number(0.0))
                .field("damping", number(0.0))
                .field("collide", Value::Bool(false)),
        )?;
        let events = sim::Events {
            contact: world.declare_event("contact_enter"),
            contact_end: world.declare_event("contact_exit"),
            sensor_enter: world.declare_event("sensor_enter"),
            sensor_exit: world.declare_event("sensor_exit"),
        };
        // Declared above with these fields, so each resolves.
        let field = |component, name| world.field(component, name).expect("a field declared above");
        let pose = read::Pose {
            x: field(transform, "x"),
            y: field(transform, "y"),
            angle: field(rotation, "angle"),
            vx: field(body, "vx"),
            vy: field(body, "vy"),
            spin: field(body, "spin"),
        };
        let ids = read::Ids { transform, rotation, body, collider, mover, tiles, joint, pose };
        let settings = Settings {
            unit: if settings.unit.is_finite() && settings.unit > 0.0 { settings.unit } else { 32.0 },
            substeps: settings.substeps.clamp(1, 16),
            ..settings
        };
        Ok(Self {
            sim: Rc::new(RefCell::new(sim::Sim::new(settings, ids, events))),
            nav: nav::Nav::new(NavSettings::default()),
            standing: nav::flat::Flat::default(),
            stood: None,
        })
    }

    /// Sets the grid paths are found on, its agent's radius and a step's budget: once,
    /// before the first step. Left alone, they are [`NavSettings::default`].
    pub fn set_navigation(&mut self, settings: NavSettings) {
        self.nav = nav::Nav::new(settings);
        self.stood = None;
    }

    /// Answers the paths asked for ([`frost_core::nav_ask`]) that this step's budget
    /// reaches, oldest first: see `nav.rs`. A step with none waiting costs one lookup.
    fn find_paths(&mut self, world: &mut World) {
        let waiting = frost_core::nav_waiting(world);
        if waiting.is_empty() {
            return;
        }
        let _span = frost_profile::span("physics.nav");
        let sim = self.sim.borrow();
        if self.stood != Some(sim.stood) {
            let settings = self.nav.settings;
            (self.standing.cell, self.standing.radius) = (settings.cell, settings.radius);
            // A change reaches the cells within the radius of it, and one cell more for
            // a place on a line of the grid.
            let reach = settings.radius + settings.cell;
            for [x0, y0, x1, y1] in self.standing.take(sim.standing()) {
                let cells = [x0 - reach, y0 - reach, x1 + reach, y1 + reach].map(|at| self.nav.cell(at));
                self.nav.grid.forget(cells);
            }
            self.stood = Some(sim.stood);
        }
        let (mut spent, mut answers) = (0u32, Vec::new());
        for ask in waiting {
            if spent >= self.nav.settings.budget {
                break;
            }
            let (path, looked) = self.nav.path(&self.standing, &ask);
            spent += looked.max(1);
            answers.push((ask.id, path));
        }
        frost_profile::count("nav.looked", u64::from(spent));
        frost_core::nav_answer(world, answers);
    }

    /// Makes the bodies the world's components describe, without stepping: call it once
    /// the scene is loaded, so that a question asked before the first step has an answer
    /// and a mistake in a collider is found when the game is loaded.
    pub fn settle(&mut self, world: &World) -> Result<(), PhysicsError> {
        let mut sim = self.sim.borrow_mut();
        let synced = sim.sync(world);
        sim.agreed(world);
        synced
    }

    /// Runs one fixed step of `dt` seconds: see the top of the crate. Call it before the
    /// scripts' step, so that they read where this step left things and its events.
    ///
    /// An entity whose components cannot be made into a body is left without one and the
    /// first such mistake is returned; everything else has been stepped.
    pub fn step(&mut self, world: &mut World, dt: f32) -> Result<(), PhysicsError> {
        let stepped = self.sim.borrow_mut().step(world, dt);
        self.find_paths(world);
        stepped
    }

    /// The simulation as it stands between two steps, to put back later with
    /// [`Physics::restore`]: Box2D's own memory and this crate's, which the world's
    /// components do not hold.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot(self.sim.borrow().keep())
    }

    /// Makes the simulation what it was when `snapshot` was taken: from this `Physics`,
    /// or from another made for the same game. Put the world back to that moment too
    /// (assign the clone taken then): the game then goes on bit for bit as it did from
    /// there the first time, and the `Physics` it was taken from is not touched.
    pub fn restore(&mut self, snapshot: &Snapshot) {
        self.sim.borrow_mut().put_back(&snapshot.0);
    }

    /// [`Physics::restore`] of a snapshot read from bytes, which may not fit: Box2D's
    /// refusal of its image, or records that are not the image's bodies, is an error
    /// (in words), not a panic. After an error this `Physics` is not whole: drop it.
    pub fn try_restore(&mut self, snapshot: &Snapshot) -> Result<(), String> {
        self.sim.borrow_mut().try_put_back(&snapshot.0)
    }

    /// How many bodies are awake. One that has lain still for a while sleeps, and is
    /// not moved again until something touches it or its `Body` is written.
    pub fn awake(&self) -> usize {
        self.sim.borrow().awake()
    }

    /// Whether the world has anything for this subsystem to do: an entity with a
    /// `Collider` or a `TileCollider` that has been given a body.
    pub fn in_use(&self) -> bool {
        !self.sim.borrow().is_empty()
    }

    /// What answers a script's `physics.ray` and `physics.overlap`: a handle that stays
    /// good for as long as it is kept.
    pub fn queries(&self) -> Rc<dyn Queries> {
        Rc::new(Asked(Rc::clone(&self.sim)))
    }

    /// Every collider's shape where it is now, in the order of the entities' slots.
    pub fn shapes(&self) -> Vec<Shape> {
        self.sim.borrow().shapes()
    }

    /// What the simulation did on its own that a game's author should know of: one
    /// line each, starting with a stable code, the latest sixteen. Today: a joint it
    /// removed because what it joined was despawned (`W1112`), and a joint between two
    /// things that never move (`W1114`).
    pub fn warnings(&self) -> Vec<String> {
        self.sim.borrow().warnings.clone()
    }

    /// How many bodies and how many joints the simulation holds now: what its work
    /// grows with. For measuring.
    pub fn sizes(&self) -> (usize, usize) {
        self.sim.borrow().sizes()
    }

    /// Every joint where it is now, in the order of the entities' slots.
    pub fn joints(&self) -> Vec<Joint> {
        self.sim.borrow().joints()
    }

    /// Every point where a dynamic body touches something now.
    pub fn contacts(&self) -> Vec<Contact> {
        self.sim.borrow().contacts()
    }
}

impl Queries for Physics {
    fn ray(&self, from: (f32, f32), to: (f32, f32), mask: u32, ignore: Option<Entity>) -> Option<RayHit> {
        self.sim.borrow().ray(from, to, mask, ignore)
    }

    fn cast(
        &self,
        centre: (f32, f32),
        size: (f32, f32),
        along: (f32, f32),
        mask: u32,
        ignore: Option<Entity>,
    ) -> Option<RayHit> {
        self.sim.borrow().cast(centre, size, along, mask, ignore)
    }

    fn overlap(
        &self,
        centre: (f32, f32),
        size: (f32, f32),
        mask: u32,
        ignore: Option<Entity>,
    ) -> Vec<Entity> {
        self.sim.borrow().overlap(centre, size, mask, ignore)
    }

    fn ground(&self, mover: Entity) -> Option<Entity> {
        self.sim.borrow().ground(mover)
    }

    fn mass(&self, entity: Entity) -> Option<Mass> {
        self.sim.borrow().mass(entity)
    }
}

/// The simulation, shared with whoever asks it questions between steps.
struct Asked(Rc<RefCell<sim::Sim>>);

impl Queries for Asked {
    fn ray(&self, from: (f32, f32), to: (f32, f32), mask: u32, ignore: Option<Entity>) -> Option<RayHit> {
        self.0.borrow().ray(from, to, mask, ignore)
    }

    fn cast(
        &self,
        centre: (f32, f32),
        size: (f32, f32),
        along: (f32, f32),
        mask: u32,
        ignore: Option<Entity>,
    ) -> Option<RayHit> {
        self.0.borrow().cast(centre, size, along, mask, ignore)
    }

    fn overlap(
        &self,
        centre: (f32, f32),
        size: (f32, f32),
        mask: u32,
        ignore: Option<Entity>,
    ) -> Vec<Entity> {
        self.0.borrow().overlap(centre, size, mask, ignore)
    }

    fn ground(&self, mover: Entity) -> Option<Entity> {
        self.0.borrow().ground(mover)
    }

    fn mass(&self, entity: Entity) -> Option<Mass> {
        self.0.borrow().mass(entity)
    }
}

impl std::fmt::Debug for Physics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Physics").field("in_use", &self.in_use()).finish()
    }
}
