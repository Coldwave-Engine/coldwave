//! 3D physics as a game sees it: [`Physics3d`] and what a project sets about it.
//!
//! A game describes its 3D physics with components, as a 2D game does, and with the 2D
//! names where they mean the same: an entity with a `Transform` and a `Collider` is in
//! the simulation, and a `Body` makes the simulation move it. Its place is `Transform.x`
//! (right), `Transform.y` (up) and `Transform.z` (towards the viewer), and its turn
//! `Transform.qx` to `qw`, a quaternion: the one Transform of a 3D game (`space = "3d"`),
//! whose scale (`sx` to `sz`) physics does not read. So a renderer that knows only
//! 2D draws a 3D game as seen from the side, and every tool that reads a place reads it.
//! A `Joint` joins two bodies, and a `Vehicle` makes a dynamic body a car on four wheels
//! (`sim3d/vehicles.rs`).
//!
//! # The same on every machine
//!
//! Jolt is built with its cross-platform determinism on (`build.rs`), steps on one
//! thread by the fixed step it is given, and makes bodies in the order of their
//! entities' slots, so the same game gives the same bits natively and in a browser.
//! Every number that says where a body is and how it moves is written into the world
//! after each step, so [`frost_core::World::checksum`] covers it.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

/// A process override from `set_workers`: 0 means the project chooses, otherwise the
/// total number of threads, including the calling thread, as for Box2D.
pub(crate) static WORKERS: AtomicU32 = AtomicU32::new(0);

use frost_core::{Entity, Mass, Queries, RayHit, RayHit3d, Schema, Value, Wheel3d, World, WorldError};

use crate::error::PhysicsError;
use crate::sim::Events;
use crate::sim3d::read::{Ids, Pose};
pub use crate::sim3d::vehicles::Unfit;
use crate::sim3d::{Kept, Sim};

/// What a project sets about its 3D physics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings3d {
    /// What pulls on dynamic bodies, in world units a second squared: x, y, z.
    pub gravity: [f32; 3],
    /// How many world units are a metre. Jolt is tuned for things between a tenth of a
    /// metre and ten metres across, and so is a game whose unit is a metre, the default.
    pub unit: f32,
    /// How many times collisions are looked for inside one fixed step. More finds fast
    /// things meeting sooner, and is slower.
    pub substeps: u32,
    /// How many of the program's worker threads (`frost_platform::workers`, one pool for
    /// everything) a step's jobs may run on besides the thread that steps, at most 16; 0
    /// runs them on the thread that steps. The same bits either way. A step uses as many
    /// of them as its work fills (`pooled::Split`), and a small one runs on the stepping
    /// thread whatever this says, as waking workers costs it more than they save; so does
    /// every step of a build without threads. `set_workers` overrides this for simulations made after that call,
    /// counting the stepping thread too.
    pub threads: u32,
}

impl Default for Settings3d {
    fn default() -> Self {
        Self { gravity: [0.0, -9.81, 0.0], unit: 1.0, substeps: 1, threads: 0 }
    }
}

/// One joint of 3D physics as it is now, for an editor to draw. In world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint3d {
    /// The entity that has the `Joint`.
    pub entity: Entity,
    /// `"distance"`, `"revolute"`, `"prismatic"`, `"weld"` or `"ball"`.
    pub kind: &'static str,
    /// Where it holds what it is joined to (the world's point when that is the world).
    pub a: [f32; 3],
    /// Where it holds its own entity.
    pub b: [f32; 3],
    /// A hinge's axle or a slider's line, one long, in the world's frame; 0 for the rest.
    pub axis: [f32; 3],
}

/// One `Vehicle` of 3D physics as it is now, for an editor to draw and a game to place
/// its wheels by. In world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vehicle3d {
    /// The entity that has the `Vehicle`.
    pub entity: Entity,
    /// Its wheels: front left, front right, back left, back right.
    pub wheels: [Wheel3d; 4],
}

/// One collider of 3D physics as lines from point to point of the world, for an overlay
/// to draw over a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Wires3d {
    /// What moves it: `"static"`, `"kinematic"`, `"dynamic"` or `"mover"`.
    pub body: &'static str,
    /// Whether it only senses.
    pub sensor: bool,
    /// Each line's two ends.
    pub lines: Vec<[[f32; 3]; 2]>,
}

/// One collider of 3D physics as it is now, for an editor to draw. In world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape3d {
    /// The entity it belongs to.
    pub entity: frost_core::Entity,
    /// What moves it: `"static"`, `"kinematic"` or `"dynamic"`.
    pub body: &'static str,
    /// `"box"`, `"sphere"`, `"capsule"`, `"cylinder"`, `"ground"`, `"mesh"` or `"hull"`.
    pub shape: &'static str,
    /// Its width, height and depth before it is turned: a sphere's are its diameter, a
    /// capsule's and a cylinder's its diameter, its height and its diameter, a ground's,
    /// a mesh's and a hull's those of the box round it (a ground's height 0).
    pub size: [f32; 3],
    /// Its middle.
    pub at: [f32; 3],
    /// How it is turned, as a quaternion: x, y, z, w.
    pub turn: [f32; 4],
    /// Whether it is a sensor.
    pub sensor: bool,
}

/// One moment of a [`Physics3d`], taken by [`Physics3d::snapshot`]: good for it and for
/// any other `Physics3d` of the same game.
#[derive(Clone, Debug)]
pub struct Snapshot3d(Kept);

impl Snapshot3d {
    /// About how many bytes it takes to keep.
    pub fn bytes(&self) -> usize {
        self.0.bytes()
    }

    /// Writes the snapshot as bytes: Jolt's state as it is, and this crate's records.
    pub fn write_into(&self, w: &mut frost_core::bytes::Writer) {
        w.put(&self.0);
    }

    /// Reads a snapshot written by [`Snapshot3d::write_into`]. Whether it fits a
    /// simulation is for [`Physics3d::try_restore`] to say.
    pub fn read_from(r: &mut frost_core::bytes::Reader<'_>) -> Result<Self, frost_core::bytes::BytesError> {
        Ok(Snapshot3d(r.take()?))
    }
}

/// The 3D physics of one world, on Jolt.
pub struct Physics3d {
    sim: Rc<RefCell<Sim>>,
    /// What the simulation said when it was made: a `threads` this machine cannot give.
    warnings: Vec<String>,
    /// The navigation, once [`Physics3d::set_navigation`] gave it its settings: the mesh
    /// paths are found on (`nav/deep.rs`).
    #[cfg(feature = "nav3d")]
    nav: Option<crate::nav::deep::Deep>,
}

/// Declares a component, or finds it when another subsystem declared the same one.
fn declare(world: &mut World, schema: Schema) -> Result<frost_core::ComponentId, WorldError> {
    match world.component(schema.name()) {
        Some(known) => Ok(known),
        None => world.declare(schema),
    }
}

impl Physics3d {
    /// Declares the 3D `Transform` (when nobody has), `Body` and `Collider` and the four
    /// events on `world`.
    pub fn new(world: &mut World, settings: Settings3d) -> Result<Self, WorldError> {
        let number = Value::F32;
        let transform = declare(world, frost_core::Space::Three.transform())?;
        let body = world.declare(
            Schema::new("Body")
                .field("kind", Value::Str("dynamic".to_owned()))
                .words("kind", &crate::read::ROLES)
                .field("vx", number(0.0))
                .field("vy", number(0.0))
                .field("vz", number(0.0))
                .field("spin_x", number(0.0))
                .field("spin_y", number(0.0))
                .field("spin_z", number(0.0))
                .field("gravity", number(1.0))
                .field("damping", number(0.0))
                .field("fixed", Value::Bool(false))
                .field("bullet", Value::Bool(false)),
        )?;
        // 2D's `Joint`, with a third side: `z`, `to_z` and the axis of a hinge or a slider.
        let joint = world.declare(
            Schema::new("Joint")
                .field("kind", Value::Str("revolute".to_owned()))
                .words("kind", &crate::sim3d::JOINTS)
                .entity("from", "")
                .entity("to", "")
                .field("x", number(0.0))
                .field("y", number(0.0))
                .field("z", number(0.0))
                .field("to_x", number(0.0))
                .field("to_y", number(0.0))
                .field("to_z", number(0.0))
                .field("axis_x", number(0.0))
                .field("axis_y", number(0.0))
                .field("axis_z", number(0.0))
                .field("angle", number(0.0))
                .field("length", number(0.0))
                .field("limit", Value::Bool(false))
                .field("min", number(0.0))
                .field("max", number(0.0))
                .field("speed", number(0.0))
                .field("power", number(0.0))
                .field("spring", number(0.0))
                .field("damping", number(0.0))
                .field("collide", Value::Bool(false))
                .field("target", number(0.0))
                .added("target"),
        )?;
        // 2D's `Mover`, with a third side to its velocity (`vz`).
        let mover = world.declare(
            Schema::new("Mover")
                .field("vx", number(0.0))
                .field("vy", number(0.0))
                .field("vz", number(0.0))
                .field("grounded", Value::Bool(false))
                .field("crushed", Value::Bool(false))
                .field("slope", number(50.0))
                .field("step", number(0.0))
                .field("air", number(0.0))
                .field("push", number(1.0))
                .field("mass", number(1.0))
                .field("drop", Value::Bool(false)),
        )?;
        let collider = world.declare(
            Schema::new("Collider")
                .field("shape", Value::Str("box".to_owned()))
                .words("shape", &crate::sim3d::SHAPES)
                .field("w", number(1.0))
                .field("h", number(1.0))
                .field("d", number(1.0))
                .field("sensor", Value::Bool(false))
                .field("senses", Value::Str("moving".to_owned()))
                .words("senses", &crate::read::SENSES)
                .field("layer", Value::I32(1))
                .field("mask", Value::I32(0xffff))
                .field("friction", number(0.6))
                .field("bounce", number(0.0))
                .field("density", number(1.0)),
        )?;
        // What makes a dynamic body a car on four wheels. After the others, so a game with
        // none has its components in the order it had them.
        let vehicle = world.declare(
            Schema::new("Vehicle")
                .field("forward", number(0.0))
                .field("right", number(0.0))
                .field("brake", number(0.0))
                .field("handbrake", number(0.0))
                .field("speed", number(0.0))
                .field("revs", number(0.0))
                .field("gear", Value::I32(0))
                .field("touching", Value::I32(0))
                .field("wheel", number(0.3))
                .field("width", number(0.2))
                .field("track", number(1.6))
                .field("front", number(1.25))
                .field("back", number(-1.25))
                .field("hang", number(-0.2))
                .field("travel", number(0.2))
                .field("spring", number(1.5))
                .field("damping", number(0.5))
                .field("steer", number(35.0))
                .field("drive", Value::Str("front".to_owned()))
                .field("torque", number(500.0))
                .field("rpm", number(6000.0))
                .field("brakes", number(1500.0))
                .field("handbrakes", number(4000.0)),
        )?;
        // Declared above with these fields, so each resolves.
        let field = |component, name| world.field(component, name).expect("a field declared above");
        let pose = Pose([
            field(transform, "x"),
            field(transform, "y"),
            field(transform, "z"),
            field(transform, "qx"),
            field(transform, "qy"),
            field(transform, "qz"),
            field(transform, "qw"),
            field(body, "vx"),
            field(body, "vy"),
            field(body, "vz"),
            field(body, "spin_x"),
            field(body, "spin_y"),
            field(body, "spin_z"),
        ]);
        let driven = ["speed", "revs", "gear", "touching"].map(|name| field(vehicle, name));
        let ids = Ids { transform, body, collider, mover, joint, vehicle, driven, pose };
        let events = Events {
            contact: world.declare_event("contact_enter"),
            contact_end: world.declare_event("contact_exit"),
            sensor_enter: world.declare_event("sensor_enter"),
            sensor_exit: world.declare_event("sensor_exit"),
        };
        let settings = Settings3d {
            unit: if settings.unit.is_finite() && settings.unit > 0.0 { settings.unit } else { 1.0 },
            substeps: settings.substeps.clamp(1, 16),
            threads: match WORKERS.load(Ordering::Relaxed) {
                0 => settings.threads.min(16),
                count => count - 1,
            },
            ..settings
        };
        // More workers than the machine has cores beside the stepping thread: as many as
        // it has (cores less one), the same bits.
        let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get() as u32);
        let most = cores.saturating_sub(1);
        let mut warnings = Vec::new();
        if settings.threads > most {
            warnings.push(format!(
                "W1116 physics.threads is {}, and this machine has {cores} cores: the physics runs on {most} worker threads here (its cores less the stepping thread's), to the same bits.",
                settings.threads
            ));
        }
        let settings = Settings3d { threads: settings.threads.min(most), ..settings };
        Ok(Self {
            sim: Rc::new(RefCell::new(Sim::new(settings, ids, events))),
            warnings,
            #[cfg(feature = "nav3d")]
            nav: None,
        })
    }

    /// Makes the bodies the world's components describe, without stepping: call it once
    /// the scene is loaded, so that a mistake in a collider is found when the game is
    /// loaded.
    pub fn settle(&mut self, world: &World) -> Result<(), PhysicsError> {
        let mut sim = self.sim.borrow_mut();
        let synced = sim.sync(world);
        sim.agreed(world);
        synced
    }

    /// Runs one fixed step of `dt` seconds. Call it before the scripts' step, so that
    /// they read where this step left things.
    ///
    /// An entity whose components cannot be made into a body is left without one and the
    /// first such mistake is returned; everything else has been stepped.
    pub fn step(&mut self, world: &mut World, dt: f32) -> Result<(), PhysicsError> {
        let stepped = self.sim.borrow_mut().step(world, dt);
        #[cfg(feature = "nav3d")]
        self.find_paths(world);
        stepped
    }

    /// Carries each mover with what it stands on, where a script, a clip or its parents
    /// moved that after the step's physics: call it once the scripts and animation have
    /// moved things, before what follows a thing moves, so a rider is on its spot in the
    /// picture of the same step. A mover not on a moved thing is left as it is.
    pub fn carry(&mut self, world: &mut World) {
        let _span = frost_profile::span("physics.carry");
        self.sim.borrow_mut().carry(world);
    }

    /// Gives the world navigation: the cells its mesh is baked in, its agent's size and a
    /// step's budget. Once, before the first step; a world never given it answers no ask.
    #[cfg(feature = "nav3d")]
    pub fn set_navigation(&mut self, settings: crate::NavSettings3d) {
        self.nav = Some(crate::nav::deep::Deep::new(settings));
        self.sim.borrow_mut().paths = true;
    }

    /// Answers the paths asked for ([`frost_core::nav_ask`]) that this step's budget
    /// reaches, oldest first: see `nav/deep.rs`. A step with none waiting costs one
    /// lookup, and bakes nothing.
    #[cfg(feature = "nav3d")]
    fn find_paths(&mut self, world: &mut World) {
        let Some(nav) = self.nav.as_mut() else { return };
        let waiting = frost_core::nav_waiting(world);
        if waiting.is_empty() {
            return;
        }
        let _span = frost_profile::span("physics.nav");
        {
            let sim = self.sim.borrow();
            let before = nav.bakes();
            nav.take(sim.standing(), sim.grounds());
            frost_profile::count("nav.baked", nav.bakes() - before);
        }
        let (mut spent, mut answers) = (0u32, Vec::new());
        for ask in waiting {
            if spent >= nav.settings.budget {
                break;
            }
            let (path, looked) = nav.path(&ask);
            spent += looked.max(1);
            answers.push((ask.id, path));
        }
        frost_profile::count("nav.looked", u64::from(spent));
        frost_core::nav_answer(world, answers);
    }

    /// What the navigation has baked so far: nothing before the first path is asked for.
    #[cfg(feature = "nav3d")]
    pub fn nav_baked(&self) -> crate::NavBaked {
        self.nav.as_ref().map(crate::nav::deep::Deep::baked).unwrap_or_default()
    }

    /// For the proof that a mesh is the same bits on every machine, and for nothing a
    /// game does: forgets every tile, makes each bake from now on keep the sums of its
    /// stages ([`crate::NavBaked::stages`]), and fills every block of memory Recast and
    /// Detour ask for with `fill` first, in every world of the program (0 unless this is
    /// called). Two runs with two fills that give one mesh show that no result reads
    /// memory it did not write.
    #[cfg(feature = "nav3d")]
    pub fn nav_prove(&mut self, fill: u8) {
        crate::recast::fill(fill);
        if let Some(nav) = self.nav.as_mut() {
            nav.forget();
            nav.proving = true;
        }
    }

    /// The simulation as it stands between two steps, to put back later with
    /// [`Physics3d::restore`]: Jolt's own state and this crate's, which the world's
    /// components do not hold.
    pub fn snapshot(&self) -> Snapshot3d {
        Snapshot3d(self.sim.borrow().keep())
    }

    /// Makes the simulation what it was when `snapshot` was taken: from this `Physics3d`,
    /// or from another made for the same game. Put the world back to that moment too
    /// (assign the clone taken then): the game then goes on bit for bit as it did from
    /// there the first time.
    pub fn restore(&mut self, snapshot: &Snapshot3d) {
        self.sim.borrow_mut().put_back(&snapshot.0);
    }

    /// [`Physics3d::restore`] of a snapshot read from bytes, which may not fit: a body,
    /// joint or vehicle that cannot be made again, or a state Jolt refuses, is an error (in
    /// words), not a panic. After an error this `Physics3d` is not whole: drop it.
    pub fn try_restore(&mut self, snapshot: &Snapshot3d) -> Result<(), String> {
        self.sim.borrow_mut().try_put_back(&snapshot.0)
    }

    /// Keeps a ground that a `Collider` of shape "ground" on a thing whose `Ground.file` is
    /// `name` becomes: `side` by `side` heights in world units, row by row from -z, over
    /// `size` world units across x and z, its middle at the thing's place; each cell split
    /// from its corner nearest -x and -z to the one nearest +x and +z, and each height kept
    /// to 8 bits within its block of 2 by 2 samples (Jolt's height field). Given before the
    /// first step; a name given again is the new one for colliders made after.
    pub fn set_ground(&mut self, name: &str, side: u32, size: [f32; 2], heights: &[f32]) {
        self.sim.borrow_mut().set_ground(name, side, size, heights);
    }

    /// Keeps a model that a `Collider` of shape "mesh" or "hull" on a thing whose
    /// `Mesh.file` is `name` becomes: its corners in world units, about the thing's place and
    /// turned and scaled with it, and its triangles as three corners each (a "mesh" is those
    /// triangles; a "hull" the convex hull of the corners). Corners at one place are made
    /// one; a triangle that names a corner past the last, or one place twice, is left out. Given before the first step; a name given again is the
    /// new one for colliders made after.
    pub fn set_model(&mut self, name: &str, points: &[[f32; 3]], triangles: &[[u32; 3]]) {
        self.sim.borrow_mut().set_model(name, points, triangles);
    }

    /// Keeps the model `name` as `before` keeps it ([`Self::set_model`]), sharing it: false when
    /// it has none, or measures in another unit.
    pub fn take_model(&mut self, name: &str, before: &Self) -> bool {
        self.sim.borrow_mut().take_model(name, &before.sim.borrow())
    }

    /// Every collider where it is now, in the order of the entities' slots.
    pub fn shapes(&self) -> Vec<Shape3d> {
        self.sim.borrow().shapes()
    }

    /// Every collider as the lines that show it where it is now, in the order of the
    /// entities' slots: a ground by its heights, a mesh and a hull by their triangles.
    pub fn wires(&self) -> Vec<Wires3d> {
        self.sim.borrow().wires()
    }

    /// How many bodies are awake. One that has lain still for a while sleeps, and is
    /// not moved again until something touches it or its `Body` is written.
    pub fn awake(&self) -> usize {
        self.sim.borrow().awake()
    }

    /// What the simulation found that its game's author should know of: one line each,
    /// starting with a stable code. Today: `threads` above the machine's cores (`W1116`), and
    /// colliders that cover more tiles than a navigation mesh holds (`W1117`).
    pub fn warnings(&self) -> Vec<String> {
        let mut warnings = self.warnings.clone();
        warnings.extend(self.sim.borrow().warnings.iter().cloned());
        #[cfg(feature = "nav3d")]
        warnings.extend(self.nav.as_ref().and_then(|nav| nav.warned.clone()));
        warnings
    }

    /// How many joints the simulation holds now: what its work grows with, beside bodies.
    pub fn joint_count(&self) -> usize {
        self.sim.borrow().joint_count()
    }

    /// Every joint where it is now, in the order of the entities' slots.
    pub fn joints(&self) -> Vec<Joint3d> {
        self.sim.borrow().joints()
    }

    /// Every `Vehicle`'s wheels where they are now, in the order of the entities' slots.
    pub fn vehicles(&self) -> Vec<Vehicle3d> {
        self.sim.borrow().vehicles()
    }

    /// The first entity whose `Vehicle` could not be made a car when the bodies were last
    /// made equal to the world ([`Physics3d::settle`], [`Physics3d::step`]), and why: it
    /// was left without one, and everything else stepped. None when every `Vehicle` is a car.
    pub fn unfit(&self) -> Option<(Entity, Unfit)> {
        self.sim.borrow().unfit()
    }

    /// How many bodies the simulation holds now: what its work grows with.
    pub fn bodies(&self) -> usize {
        self.sim.borrow().bodies()
    }

    /// What scripts ask the simulation between steps (today a ray, [`Queries::ray3d`]),
    /// answered from where it is when they ask.
    pub fn queries(&self) -> Rc<dyn Queries> {
        Rc::new(Asked(Rc::clone(&self.sim)))
    }
}

/// The simulation, shared with whoever asks it questions between steps. A 3D game asks
/// what a ray meets and what a mover stands on; the other 2D questions answer nothing.
struct Asked(Rc<RefCell<Sim>>);

impl Queries for Asked {
    fn ray(&self, _: (f32, f32), _: (f32, f32), _: u32, _: Option<Entity>) -> Option<RayHit> {
        None
    }

    fn cast(&self, _: (f32, f32), _: (f32, f32), _: (f32, f32), _: u32, _: Option<Entity>) -> Option<RayHit> {
        None
    }

    fn overlap(&self, _: (f32, f32), _: (f32, f32), _: u32, _: Option<Entity>) -> Vec<Entity> {
        Vec::new()
    }

    fn ground(&self, mover: Entity) -> Option<Entity> {
        self.0.borrow().ground(mover)
    }

    fn mass(&self, _: Entity) -> Option<Mass> {
        None
    }

    fn ray3d(&self, from: [f32; 3], to: [f32; 3], mask: u32, ignore: Option<Entity>) -> Option<RayHit3d> {
        self.0.borrow().ray(from, to, mask, ignore)
    }

    fn cast3d(
        &self,
        shape: frost_core::Probe3d,
        centre: [f32; 3],
        size: [f32; 3],
        along: [f32; 3],
        mask: u32,
        ignore: Option<Entity>,
    ) -> Option<RayHit3d> {
        self.0.borrow().cast((shape, size), centre, along, mask, ignore)
    }

    fn overlap3d(
        &self,
        shape: frost_core::Probe3d,
        centre: [f32; 3],
        size: [f32; 3],
        mask: u32,
        ignore: Option<Entity>,
    ) -> Vec<Entity> {
        self.0.borrow().overlap((shape, size), centre, mask, ignore)
    }

    fn mass3d(&self, entity: Entity) -> Option<frost_core::Mass3d> {
        self.0.borrow().mass(entity)
    }

    fn wheels3d(&self, entity: Entity) -> Option<[Wheel3d; 4]> {
        self.0.borrow().wheels(entity)
    }

    fn joint3d(&self, entity: Entity) -> Option<frost_core::JointState3d> {
        self.0.borrow().joint_state(entity)
    }

    #[cfg(feature = "nav3d")]
    fn paths3d(&self) -> bool {
        self.0.borrow().paths
    }
}

impl std::fmt::Debug for Physics3d {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Physics3d").field("bodies", &self.bodies()).finish()
    }
}
