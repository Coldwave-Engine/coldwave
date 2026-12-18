//! The calls into `shim.c`, which is the only code that touches Box2D. This file is the
//! crate's only `unsafe`: every function here is safe to call, and takes and returns
//! plain numbers, so nothing of Box2D's is visible past it.
//!
//! Why each call is sound comes down to the same few facts, said once here and pointed
//! to from each block:
//!
//! - **Handles.** A [`Space`] is made by `vp_world_create` and destroyed once, in its
//!   `Drop`. A [`Body`] is only made by [`Space::body`] and destroyed by
//!   [`Space::destroy`], which takes it by value; Box2D checks a handle's generation and
//!   asserts on a stale one in a debug build of the C code, and the Rust side never keeps
//!   one past its destruction (`bodies.rs` owns them all). A handle names its world's
//!   slot as well: one kept in a snapshot is made this space's ([`Space::own`]) when the
//!   snapshot is put back, here or in another space of the same game, and is checked
//!   ([`Space::holds`]) before any call uses it. Unmade, it would name the space the
//!   snapshot came from: its bodies moved from here, or, gone there, read past Box2D's
//!   arrays.
//! - **Arrays.** Every pointer comes from a slice or an array that lives for the length of
//!   the call, with the length passed beside it or fixed by the function's comment in
//!   `shim.c`. The C side reads or writes no more than that and keeps no pointer.
//! - **Threads.** A `Space` is not `Send` or `Sync` (it holds a raw marker), so no two
//!   calls into one world run at once. With workers ([`set_workers`]) Box2D runs parts
//!   of one step on the program's pool of workers, inside `vp_world_step` and finished before
//!   it returns: each part is Box2D's own code on its own data, and the shim installs
//!   no callback that would run Rust or touch anything shared during a step.
#![allow(unsafe_code)]

use std::ffi::{c_int, c_void};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

/// A part of a step, as Box2D hands it over: a function to run once with its context.
type Task = unsafe extern "C" fn(*mut c_void);
/// How Box2D hands a part over: [`enqueue`].
type Enqueue = extern "C" fn(Task, *mut c_void, *mut c_void) -> *mut c_void;
/// How Box2D waits for one: [`finish`].
type Finish = extern "C" fn(*mut c_void, *mut c_void);

extern "C" {
    fn vp_world_create(
        gravity_x: f32,
        gravity_y: f32,
        workers: c_int,
        enqueue: Option<Enqueue>,
        finish: Option<Finish>,
    ) -> u32;
    fn vp_world_destroy(world: u32);
    fn vp_world_step(world: u32, dt: f32, substeps: c_int);
    #[cfg(feature = "workers")]
    fn vp_world_set_workers(world: u32, workers: c_int);
    #[cfg(feature = "workers")]
    fn vp_world_work(world: u32) -> c_int;
    fn vp_world_save(world: u32, image: *mut u8, capacity: c_int) -> c_int;
    fn vp_world_awake(world: u32) -> c_int;
    fn vp_world_restore(world: u32, image: *const u8, size: c_int) -> c_int;
    fn vp_body_tag(body: u64, tag: u32, one_way: u32, platform: u64);
    fn vp_body_valid(body: u64) -> c_int;
    fn vp_body_create(
        world: u32,
        kind: c_int,
        x: f32,
        y: f32,
        angle: f32,
        gravity: f32,
        damping: f32,
        fixed: c_int,
        bullet: c_int,
    ) -> u64;
    fn vp_body_destroy(body: u64);
    fn vp_body_get(body: u64, out: *mut f32);
    fn vp_body_set_pose(body: u64, x: f32, y: f32, angle: f32);
    fn vp_body_set_velocity(body: u64, vx: f32, vy: f32, spin: f32);
    fn vp_body_mass(body: u64) -> f32;
    fn vp_body_pull(body: u64, out: *mut f32);
    fn vp_body_weight(body: u64, out: *mut f32);
    fn vp_body_impulse(body: u64, ix: f32, iy: f32, px: f32, py: f32);
    fn vp_body_force(body: u64, fx: f32, fy: f32, px: f32, py: f32);
    fn vp_shape_create(
        body: u64,
        kind: c_int,
        numbers: *const f32,
        count: c_int,
        tag: u32,
        sensor: c_int,
        category: u64,
        mask: u64,
        friction: f32,
        bounce: f32,
        density: f32,
        tangent: f32,
    ) -> c_int;
    fn vp_chain_create(
        body: u64,
        points: *const f32,
        count: c_int,
        tag: u32,
        category: u64,
        mask: u64,
        friction: f32,
        bounce: f32,
    );
    fn vp_events(world: u32, which: c_int, pairs: *mut u32, capacity: c_int) -> c_int;
    fn vp_event_count(world: u32, which: c_int) -> c_int;
    fn vp_body_contacts(body: u64, points: *mut f32, tags: *mut u32, capacity: c_int) -> c_int;
    fn vp_ray(
        world: u32,
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        category: u64,
        mask: u64,
        skip: u32,
        out: *mut f32,
        tag: *mut u32,
    ) -> c_int;
    fn vp_cast(
        world: u32,
        x: f32,
        y: f32,
        hw: f32,
        hh: f32,
        dx: f32,
        dy: f32,
        category: u64,
        mask: u64,
        skip: u32,
        out: *mut f32,
        tag: *mut u32,
    ) -> c_int;
    fn vp_overlap_box(
        world: u32,
        x: f32,
        y: f32,
        half_w: f32,
        half_h: f32,
        category: u64,
        mask: u64,
        tags: *mut u32,
        capacity: c_int,
    ) -> c_int;
    fn vp_mover_collide(
        world: u32,
        x: f32,
        y: f32,
        half: f32,
        radius: f32,
        category: u64,
        mask: u64,
        planes: *mut f32,
        tags: *mut u32,
        capacity: c_int,
    ) -> c_int;
    fn vp_mover_cast(
        world: u32,
        x: f32,
        y: f32,
        half: f32,
        radius: f32,
        dx: f32,
        dy: f32,
        category: u64,
        mask: u64,
    ) -> f32;
    fn vp_cos_sin(radians: f32, out: *mut f32);
    fn vp_joint_create(
        world: u32,
        body_a: u64,
        body_b: u64,
        kind: c_int,
        numbers: *const f32,
        limit: c_int,
        collide: c_int,
    ) -> u64;
    fn vp_joint_destroy(joint: u64) -> c_int;
    fn vp_joint_motor(joint: u64, kind: c_int, speed: f32, power: f32);
    fn vp_joint_points(joint: u64, out: *mut f32) -> c_int;
}

/// A joint between two bodies. Box2D removes it with either body, so every use asks
/// first whether it is still there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Joint(u64);

/// What a joint is made from: see `vp_joint_create` in `shim.c` for the twelve numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Link {
    /// 0 distance, 1 revolute, 2 prismatic, 3 weld, 4 wheel.
    pub(crate) kind: u8,
    pub(crate) numbers: [f32; 12],
    pub(crate) limit: bool,
    pub(crate) collide: bool,
}

/// How a body moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Never moves.
    Static = 0,
    /// Moves at the velocity it is given, and nothing pushes it.
    Kinematic = 1,
    /// Moved by forces and contacts.
    Dynamic = 2,
}

/// A shape, in metres about its body's centre.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Form {
    /// A box by its half width and half height.
    Box(f32, f32),
    /// A circle by its radius.
    Circle(f32),
    /// A capsule: its two centres' x and y, then its radius.
    Capsule([f32; 5]),
    /// A convex polygon: x and y of up to eight points.
    Polygon(Vec<f32>),
    /// A line between two points: x and y of each.
    Segment([f32; 4]),
}

/// What a shape is made of and what it meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Surface {
    /// What the shape carries in events and queries.
    pub(crate) tag: u32,
    /// Whether it only reports what is inside it.
    pub(crate) sensor: bool,
    /// The bits that say what the shape is, and the bits of what it meets.
    pub(crate) category: u64,
    pub(crate) mask: u64,
    pub(crate) friction: f32,
    pub(crate) bounce: f32,
    pub(crate) density: f32,
    /// The speed its surface runs at, clockwise round it, in metres a second.
    pub(crate) tangent: f32,
}

/// Which pairs of shapes [`Space::events`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Happened {
    /// A shape came into a sensor: the sensor first.
    Entered = 0,
    /// A shape left a sensor.
    Left = 1,
    /// Two shapes began to touch.
    Touched = 2,
    /// Two shapes stopped touching.
    Parted = 3,
}

/// A body in a [`Space`]. It is a number; the space checks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Body(u64);

/// Where a body is and how it moves: metres, radians, and both a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Motion {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) angle: f32,
    pub(crate) vx: f32,
    pub(crate) vy: f32,
    pub(crate) spin: f32,
}

/// What a ray met.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RayMet {
    pub(crate) tag: u32,
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) nx: f32,
    pub(crate) ny: f32,
    pub(crate) fraction: f32,
}

/// One thing a mover touches: the surface's normal, how deep the mover is in it, the
/// touched point relative to the mover, and the shape's tag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Touch {
    pub(crate) nx: f32,
    pub(crate) ny: f32,
    pub(crate) depth: f32,
    pub(crate) px: f32,
    pub(crate) py: f32,
    pub(crate) tag: u32,
}

/// One point where two shapes touch now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Point {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) nx: f32,
    pub(crate) ny: f32,
    pub(crate) tags: (u32, u32),
}

/// A query's two sets of bits: what the asker is, and what it wants to find.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Filter {
    pub(crate) category: u64,
    pub(crate) mask: u64,
}

/// Held while a world is made or destroyed: see [`Space::new`].
static WORLDS: Mutex<()> = Mutex::new(());

/// How many threads a world made from now on steps with, the calling one among them.
static WORKERS: AtomicUsize = AtomicUsize::new(1);

/// The most workers a world is given.
pub(crate) const MOST_WORKERS: usize = 16;

/// Makes the worlds made from now on step on `count` threads, the calling one and
/// `count - 1` of the program's pool of workers (`frost_platform::workers`); 1 is one
/// thread, as Box2D was always run. Box2D's step comes to the same bits on any number
/// (`tests/workers.rs` holds it to that). Without the `workers` feature (a web build, which
/// has no threads, and a player, which never asks) every world steps on one thread.
pub(crate) fn set_workers(count: usize) {
    let count = if cfg!(feature = "workers") { count.clamp(1, MOST_WORKERS) } else { 1 };
    WORKERS.store(count, Ordering::Relaxed);
}

/// The number of threads a world made now steps with.
pub(crate) fn workers() -> usize {
    WORKERS.load(Ordering::Relaxed)
}

/// How many parts of steps Box2D has handed to the pool in this program.
static HANDED: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn handed() -> usize {
    HANDED.load(Ordering::Relaxed)
}

/// Runs one of Jolt's jobs (`Pooled::run` in `jolt_jobs.h`): the job, and the number in
/// the pool of the thread running it.
#[cfg(feature = "3d")]
pub(crate) type Run = unsafe extern "C" fn(job: *mut c_void, slot: u32);

/// How Jolt hands a job to the pool: [`hand_job`].
#[cfg(feature = "3d")]
pub(crate) type Hand = extern "C" fn(handed: *mut c_void, run: Run, job: *mut c_void);

/// What a 3D step has handed to the pool and not yet waited for: filled from any thread
/// that queues a job (Jolt queues a job when the last it waits on ends, wherever that ran).
#[cfg(feature = "3d")]
pub(crate) type Unfinished = std::sync::Mutex<Vec<frost_platform::workers::Handed>>;

/// How a space of `threads` workers hands Jolt's jobs to the pool, grown for it; or `None`.
#[cfg(feature = "3d")]
pub(crate) fn pool(threads: u32) -> Option<Hand> {
    (threads > 0).then(|| {
        frost_platform::workers::grow(threads as usize);
        hand_job as Hand
    })
}

/// Waits for every job a 3D step handed to the pool, after the step: each is done once
/// the step returns, but a worker may not yet have come to the one it was handed, which
/// still holds Jolt's job. Each is waited for, or run here, so none is left.
#[cfg(feature = "3d")]
pub(crate) fn finish_jobs(handed: &Unfinished) {
    for one in std::mem::take(&mut *handed.lock().unwrap_or_else(PoisonError::into_inner)) {
        one.finish();
    }
}

#[cfg(feature = "3d")]
/// Hands one of Jolt's jobs to the program's pool (`Hand` in `jolt.cpp`), and keeps it in
/// the space's [`Unfinished`], which `jolt::Space::step` waits on: the other way C code
/// reaches the pool, beside Box2D's `enqueue`.
pub(crate) extern "C" fn hand_job(handed: *mut c_void, run: Run, job: *mut c_void) {
    // The job's address, as a number: Jolt keeps the job alive until `run` gives back the
    // reference taken for it, and `run` is the only code to use it.
    let job = job as usize;
    // SAFETY: Jolt's own function with the job it gave with it, run once: the pool runs a
    // piece of work it took off its queue once, and a job already run by another thread
    // only gives back its reference.
    let work = move || unsafe { run(job as *mut c_void, frost_platform::workers::number() as u32) };
    let one = frost_platform::workers::hand(Box::new(work));
    HANDED.fetch_add(1, Ordering::Relaxed);
    // SAFETY: `handed` is the address of a space's `Unfinished` (`Space::new`), which lives
    // as long as the space, and this is called only inside that space's step.
    let handed = unsafe { &*handed.cast_const().cast::<Unfinished>() };
    handed.lock().unwrap_or_else(PoisonError::into_inner).push(one);
}

/// Box2D hands over a part of its step: it is queued for the program's pool of workers
/// (`frost_platform::workers`), and what is returned is what [`finish`] waits on.
#[cfg(feature = "workers")]
extern "C" fn enqueue(task: Task, context: *mut c_void, _: *mut c_void) -> *mut c_void {
    // A small step's part runs here and now, which Box2D is told by no handle: as with a
    // task system of one thread, the same bits.
    if crate::pooled::HERE.with(std::cell::Cell::get) {
        // SAFETY: Box2D's own function with the context it gave with it, run once.
        unsafe { task(context) };
        return std::ptr::null_mut();
    }
    // Box2D's context, as a number: Box2D owns what it points at until the part has run,
    // and the part is the only code to use it.
    let context = context as usize;
    // SAFETY: Box2D's own function with the context it gave with it, run once ("Threads"):
    // the pool runs work it took off the queue, and only once.
    let part = move || unsafe { task(context as *mut c_void) };
    let handed = frost_platform::workers::hand(Box::new(part));
    HANDED.fetch_add(1, Ordering::Relaxed);
    Box::into_raw(Box::new(handed)).cast()
}

/// Box2D waits for a part it handed over. While it has not run, the waiting thread runs
/// parts itself, so a step goes on whether or not a thread of the pool is free: Box2D's
/// solver is made to go on with fewer threads than workers, or none.
#[cfg(feature = "workers")]
extern "C" fn finish(handle: *mut c_void, _: *mut c_void) {
    // SAFETY: `handle` is what `enqueue` returned for this part, and Box2D finishes each
    // part once: the box made there is taken back here, once.
    let handed = unsafe { Box::from_raw(handle.cast::<frost_platform::workers::Handed>()) };
    handed.finish();
}

/// The most planes one look around a mover returns. A capsule in a corner of tiles and
/// boxes touches a handful.
const TOUCHES: usize = 16;

/// What says that no slot's shapes are passed over: no slot is as high.
const NO_SLOT: u32 = u32::MAX;

/// One Box2D world. Dropping it frees every body in it.
#[derive(Debug)]
pub(crate) struct Space {
    world: u32,
    /// How many threads its steps use (`pooled::Split`), and how many Box2D splits for now.
    #[cfg(feature = "workers")]
    split: (crate::pooled::Split, usize),
    /// Not `Send`, not `Sync`: see "Threads" at the top.
    alone: PhantomData<*const ()>,
}

impl Space {
    /// A world with this gravity, in metres a second squared, and nothing in it.
    pub(crate) fn new(gravity: (f32, f32)) -> Self {
        let _one_at_a_time = WORLDS.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: two numbers in, a handle out ("Handles"). Box2D keeps its worlds in one
        // table with no lock of its own, so making and destroying them is done under
        // `WORLDS`: two games in one program may be loaded on two threads.
        let workers = workers();
        let (enqueue, finish): (Option<Enqueue>, Option<Finish>) = match workers {
            1 => (None, None),
            #[cfg(feature = "workers")]
            _ => {
                frost_platform::workers::grow(workers - 1);
                (Some(enqueue), Some(finish))
            }
            #[cfg(not(feature = "workers"))]
            _ => unreachable!("one thread without the `workers` feature (`set_workers`)"),
        };
        let world = unsafe { vp_world_create(gravity.0, gravity.1, workers as c_int, enqueue, finish) };
        // More games with physics at once than Box2D has room for is not a state to go on from.
        assert!(world != 0, "E1109: Box2D has room for {} simulations, all in use", crate::MOST_WORLDS_2D);
        Self {
            world,
            #[cfg(feature = "workers")]
            split: (crate::pooled::Split::new(workers), workers),
            alone: PhantomData,
        }
    }

    /// Moves everything by `dt` seconds, in `substeps` smaller steps, on the threads its work fills.
    pub(crate) fn step(&mut self, dt: f32, substeps: u32) {
        // Split for the threads its work fills; a step of one runs its parts as handed over.
        #[cfg(feature = "workers")]
        let _awake = {
            // SAFETY: a live world ("Handles"); a number out.
            let work = unsafe { vp_world_work(self.world) }.max(0) as usize;
            let threads = self.split.0.next(work, crate::pooled::PER_2D);
            crate::pooled::HERE.with(|here| here.set(threads == 1));
            if threads != self.split.1 {
                // SAFETY: a live world ("Handles") between steps; a number in.
                unsafe { vp_world_set_workers(self.world, threads as c_int) };
                self.split.1 = threads;
            }
            crate::pooled::hold(threads)
        };
        // SAFETY: the world is alive ("Handles") and nothing else runs ("Threads").
        unsafe { vp_world_step(self.world, dt, substeps as c_int) };
    }

    /// How many bodies are awake: those the next step moves. A body that has lain still
    /// for half a second sleeps, with everything it touches, until something wakes it.
    pub(crate) fn awake(&self) -> usize {
        // SAFETY: a live world ("Handles").
        unsafe { vp_world_awake(self.world) }.max(0) as usize
    }

    /// Box2D's image of the simulation as it stands: every body, what touches, what is
    /// warmed up and what sleeps. Taken between steps.
    pub(crate) fn image(&self) -> Vec<u8> {
        // SAFETY: a live world ("Handles"); a null image only counts the bytes.
        let size = unsafe { vp_world_save(self.world, std::ptr::null_mut(), 0) }.max(0);
        let mut image = vec![0_u8; size as usize];
        // SAFETY: `image` has room for `size` bytes, the capacity given ("Arrays").
        let written = unsafe { vp_world_save(self.world, image.as_mut_ptr(), size) };
        assert!(written == size, "E1115: Box2D's image of the simulation changed size between two looks");
        image
    }

    /// Makes the simulation what `image` says: taken from this space, or from another
    /// of the same game. The handles of what was there then are good again once they are
    /// this space's ([`Space::own`]), and those made since are not. The shapes' tags are
    /// emptied: [`Space::tag`] gives them back. False when Box2D refuses the image, and
    /// the world is then as it was: Box2D checks the image's
    /// header, version, the layout of what it copies and its length before it touches the
    /// world; what the copied parts say inside is trusted (see `docs/multiplayer.md`).
    pub(crate) fn try_put_back(&mut self, image: &[u8]) -> bool {
        let Ok(size) = c_int::try_from(image.len()) else { return false };
        // SAFETY: a live world ("Handles") and `image` with its own length ("Arrays").
        unsafe { vp_world_restore(self.world, image.as_ptr(), size) != 0 }
    }

    /// The bits of a handle that name its world's slot: Box2D's `world0`.
    const SLOT: u64 = 0xffff << 16;

    /// A body handle kept in a snapshot, made this space's: Box2D's image keeps the
    /// index and generation of every body, and the world it is put into keeps its own
    /// slot.
    pub(crate) fn own(&self, body: Body) -> Body {
        Body((body.0 & !Self::SLOT) | (u64::from(self.slot()) << 16))
    }

    /// The same for a joint handle.
    pub(crate) fn own_joint(&self, joint: Joint) -> Joint {
        Joint((joint.0 & !Self::SLOT) | (u64::from(self.slot()) << 16))
    }

    /// Box2D's slot of this space's world: its index, less one.
    fn slot(&self) -> u16 {
        ((self.world >> 16) as u16).wrapping_sub(1)
    }

    /// Whether a body handle names a living body of this space.
    pub(crate) fn holds(&self, body: Body) -> bool {
        // SAFETY: numbers in; Box2D checks the slot, the index and the generation.
        (body.0 & Self::SLOT) >> 16 == u64::from(self.slot()) && unsafe { vp_body_valid(body.0) } != 0
    }

    /// Gives every shape of a body its tag again: `tag`, with `one_way` on a shape whose
    /// category is among the bits of `platform`.
    pub(crate) fn tag(&mut self, body: Body, tag: u32, one_way: u32, platform: u64) {
        // SAFETY: a live body ("Handles"); numbers in, nothing kept.
        unsafe { vp_body_tag(body.0, tag, one_way, platform) };
    }

    /// Makes a body with no shape yet.
    pub(crate) fn body(
        &mut self,
        kind: Kind,
        at: Motion,
        gravity: f32,
        damping: f32,
        fixed: bool,
        bullet: bool,
    ) -> Body {
        // SAFETY: numbers in, a handle out, on a live world ("Handles").
        let body = unsafe {
            vp_body_create(
                self.world,
                kind as c_int,
                at.x,
                at.y,
                at.angle,
                gravity,
                damping,
                c_int::from(fixed),
                c_int::from(bullet),
            )
        };
        let body = Body(body);
        if (at.vx, at.vy, at.spin) != (0.0, 0.0, 0.0) {
            self.set_velocity(body, at.vx, at.vy, at.spin);
        }
        body
    }

    /// Joins body `b` to body `a`.
    pub(crate) fn join(&mut self, a: Body, b: Body, link: &Link) -> Joint {
        // SAFETY: two live bodies of this world ("Handles") and an array of the twelve
        // numbers the function reads, alive for the call ("Arrays").
        Joint(unsafe {
            vp_joint_create(
                self.world,
                a.0,
                b.0,
                c_int::from(link.kind),
                link.numbers.as_ptr(),
                c_int::from(link.limit),
                c_int::from(link.collide),
            )
        })
    }

    /// Removes a joint, if Box2D has not already removed it with one of its bodies.
    pub(crate) fn unjoin(&mut self, joint: Joint) {
        // SAFETY: the C side asks Box2D whether the handle is still good before it
        // uses it, so a stale one is harmless ("Handles").
        unsafe { vp_joint_destroy(joint.0) };
    }

    /// Changes a joint's motor.
    pub(crate) fn drive(&mut self, joint: Joint, kind: u8, speed: f32, power: f32) {
        // SAFETY: numbers in; a stale handle is asked about first on the C side and
        // then nothing is done ("Handles").
        unsafe { vp_joint_motor(joint.0, c_int::from(kind), speed, power) };
    }

    /// The two points a joint holds, in the world: on the body joined to, then on the
    /// body that has the joint. `None` when the joint is gone.
    pub(crate) fn held(&self, joint: Joint) -> Option<[f32; 4]> {
        let mut out = [0.0; 4];
        // SAFETY: room for the four numbers written; a stale handle is asked about
        // first on the C side and then writes nothing ("Handles", "Arrays").
        (unsafe { vp_joint_points(joint.0, out.as_mut_ptr()) } != 0).then_some(out)
    }

    /// Removes a body and its shapes.
    pub(crate) fn destroy(&mut self, body: Body) {
        // SAFETY: the handle is given up here and not used again ("Handles").
        unsafe { vp_body_destroy(body.0) };
    }

    /// Gives a body a shape. Returns false, and adds nothing, when a polygon's points do
    /// not make one.
    pub(crate) fn shape(&mut self, body: Body, form: &Form, surface: Surface) -> bool {
        let (kind, numbers): (c_int, &[f32]) = match form {
            Form::Box(half_w, half_h) => (0, &[*half_w, *half_h]),
            Form::Circle(radius) => (1, std::slice::from_ref(radius)),
            Form::Capsule(numbers) => (2, numbers),
            Form::Polygon(points) => (3, points),
            Form::Segment(numbers) => (4, numbers),
        };
        // SAFETY: `numbers` holds what each kind reads, by the match above and the
        // comment on `vp_shape_create`, and its length goes with it ("Arrays").
        let made = unsafe {
            vp_shape_create(
                body.0,
                kind,
                numbers.as_ptr(),
                numbers.len() as c_int,
                surface.tag,
                c_int::from(surface.sensor),
                surface.category,
                surface.mask,
                surface.friction,
                surface.bounce,
                surface.density,
                surface.tangent,
            )
        };
        made != 0
    }

    /// Gives a body a closed outline, solid on the left of the way its points go round:
    /// x and y of four points or more. Fewer is ignored.
    pub(crate) fn outline(&mut self, body: Body, points: &[f32], surface: Surface) {
        if points.len() < 8 {
            return;
        }
        // SAFETY: pairs of floats with their count; Box2D copies them ("Arrays").
        unsafe {
            vp_chain_create(
                body.0,
                points.as_ptr(),
                points.len() as c_int,
                surface.tag,
                surface.category,
                surface.mask,
                surface.friction,
                surface.bounce,
            );
        }
    }

    /// Where a body is and how it moves.
    pub(crate) fn motion(&self, body: Body) -> Motion {
        let mut out = [0.0_f32; 6];
        // SAFETY: `vp_body_get` writes six floats ("Arrays") for a live body ("Handles").
        unsafe { vp_body_get(body.0, out.as_mut_ptr()) };
        let [x, y, angle, vx, vy, spin] = out;
        Motion { x, y, angle, vx, vy, spin }
    }

    /// Puts a body somewhere else, as it is, and wakes it.
    pub(crate) fn set_pose(&mut self, body: Body, x: f32, y: f32, angle: f32) {
        // SAFETY: numbers for a live body ("Handles").
        unsafe { vp_body_set_pose(body.0, x, y, angle) };
    }

    /// Moves a body by so much, as it is, and wakes it.
    pub(crate) fn shift(&self, body: Body, by: (f32, f32)) {
        let now = self.motion(body);
        // SAFETY: numbers for a live body ("Handles").
        unsafe { vp_body_set_pose(body.0, now.x + by.0, now.y + by.1, now.angle) };
    }

    /// Sets how a body moves, and wakes it.
    pub(crate) fn set_velocity(&mut self, body: Body, vx: f32, vy: f32, spin: f32) {
        // SAFETY: numbers for a live body ("Handles").
        unsafe { vp_body_set_velocity(body.0, vx, vy, spin) };
    }

    /// A body's mass in kilograms: 0 for one that is not dynamic.
    pub(crate) fn mass(&self, body: Body) -> f32 {
        // SAFETY: a live body ("Handles").
        unsafe { vp_body_mass(body.0) }
    }

    /// A body's mass, how hard it is to turn about its centre of mass, and where that
    /// centre is.
    pub(crate) fn weight(&self, body: Body) -> [f32; 4] {
        let mut out = [0.0_f32; 4];
        // SAFETY: `vp_body_weight` writes four floats ("Arrays") for a live body ("Handles").
        unsafe { vp_body_weight(body.0, out.as_mut_ptr()) };
        out
    }

    /// Presses on a body at a point of the world with a force, for the step to come.
    pub(crate) fn press(&self, body: Body, force: (f32, f32), at: (f32, f32)) {
        // SAFETY: numbers for a live body ("Handles").
        unsafe { vp_body_force(body.0, force.0, force.1, at.0, at.1) };
    }

    /// How fast gravity speeds a body up, each second.
    pub(crate) fn pull(&self, body: Body) -> (f32, f32) {
        let mut out = [0.0_f32; 2];
        // SAFETY: `vp_body_pull` writes two floats ("Arrays") for a live body ("Handles").
        unsafe { vp_body_pull(body.0, out.as_mut_ptr()) };
        (out[0], out[1])
    }

    /// Pushes a body at a point of the world.
    pub(crate) fn push(&self, body: Body, impulse: (f32, f32), at: (f32, f32)) {
        // SAFETY: numbers for a live body ("Handles").
        unsafe { vp_body_impulse(body.0, impulse.0, impulse.1, at.0, at.1) };
    }

    /// Adds the last step's pairs of one kind to `pairs`, as the tags of the two shapes.
    pub(crate) fn events(&self, which: Happened, pairs: &mut Vec<(u32, u32)>) {
        // SAFETY: a live world ("Handles").
        let most = unsafe { vp_event_count(self.world, which as c_int) }.max(0) as usize;
        let mut tags = vec![0_u32; most * 2];
        // SAFETY: `tags` has room for `most` pairs and that is the capacity given
        // ("Arrays"); the count that comes back is no more.
        let written = unsafe { vp_events(self.world, which as c_int, tags.as_mut_ptr(), most as c_int) };
        pairs.extend(
            tags.as_chunks::<2>().0.iter().take(written.max(0) as usize).map(|pair| (pair[0], pair[1])),
        );
    }

    /// Adds the points where a body touches others now to `points`.
    pub(crate) fn contacts(&self, body: Body, points: &mut Vec<Point>) {
        const MOST: usize = 32;
        let (mut numbers, mut tags) = ([0.0_f32; MOST * 4], [0_u32; MOST * 2]);
        // SAFETY: both arrays have room for `MOST` points, the capacity given ("Arrays").
        let written =
            unsafe { vp_body_contacts(body.0, numbers.as_mut_ptr(), tags.as_mut_ptr(), MOST as c_int) };
        for at in 0..(written.max(0) as usize).min(MOST) {
            let [x, y, nx, ny] = [0, 1, 2, 3].map(|part| numbers[at * 4 + part]);
            points.push(Point { x, y, nx, ny, tags: (tags[at * 2], tags[at * 2 + 1]) });
        }
    }

    /// The first shape a ray from `from` along `along` meets, the shapes of the slot
    /// `skip` passed over.
    pub(crate) fn ray(
        &self,
        from: (f32, f32),
        along: (f32, f32),
        filter: Filter,
        skip: Option<u32>,
    ) -> Option<RayMet> {
        let (mut out, mut tag) = ([0.0_f32; 5], 0_u32);
        // SAFETY: `vp_ray` writes five floats and one tag ("Arrays") on a live world.
        let hit = unsafe {
            vp_ray(
                self.world,
                from.0,
                from.1,
                along.0,
                along.1,
                filter.category,
                filter.mask,
                skip.unwrap_or(NO_SLOT),
                out.as_mut_ptr(),
                &mut tag,
            )
        };
        let [x, y, nx, ny, fraction] = out;
        (hit != 0).then_some(RayMet { tag, x, y, nx, ny, fraction })
    }

    /// The first shape a box meets when moved along `along`: where they touch, and how
    /// much of the move was made.
    pub(crate) fn cast(
        &self,
        centre: (f32, f32),
        half: (f32, f32),
        along: (f32, f32),
        filter: Filter,
        skip: Option<u32>,
    ) -> Option<RayMet> {
        let (mut out, mut tag) = ([0.0_f32; 5], 0_u32);
        // SAFETY: `vp_cast` writes five floats and one tag ("Arrays") on a live world.
        let hit = unsafe {
            vp_cast(
                self.world,
                centre.0,
                centre.1,
                half.0,
                half.1,
                along.0,
                along.1,
                filter.category,
                filter.mask,
                skip.unwrap_or(NO_SLOT),
                out.as_mut_ptr(),
                &mut tag,
            )
        };
        let [x, y, nx, ny, fraction] = out;
        (hit != 0).then_some(RayMet { tag, x, y, nx, ny, fraction })
    }

    /// The tags of the shapes that touch a box, by its centre and half sizes, in the
    /// order Box2D finds them: sort before use.
    pub(crate) fn overlap(&self, centre: (f32, f32), half: (f32, f32), filter: Filter) -> Vec<u32> {
        let mut tags = vec![0_u32; 64];
        loop {
            // SAFETY: `tags` and its length ("Arrays"); the count returned may be larger
            // than what was written, and then the call is made again with room for all.
            let count = unsafe {
                vp_overlap_box(
                    self.world,
                    centre.0,
                    centre.1,
                    half.0,
                    half.1,
                    filter.category,
                    filter.mask,
                    tags.as_mut_ptr(),
                    tags.len() as c_int,
                )
            }
            .max(0) as usize;
            if count <= tags.len() {
                tags.truncate(count);
                return tags;
            }
            tags.resize(count, 0);
        }
    }

    /// What an upright capsule at `at` touches. Its two centres are `half` above and
    /// below `at`.
    pub(crate) fn touches(&self, at: (f32, f32), half: f32, radius: f32, filter: Filter) -> Vec<Touch> {
        let (mut planes, mut tags) = ([0.0_f32; TOUCHES * 5], [0_u32; TOUCHES]);
        // SAFETY: both arrays have room for `TOUCHES` planes, the capacity given ("Arrays").
        let count = unsafe {
            vp_mover_collide(
                self.world,
                at.0,
                at.1,
                half,
                radius,
                filter.category,
                filter.mask,
                planes.as_mut_ptr(),
                tags.as_mut_ptr(),
                TOUCHES as c_int,
            )
        };
        (0..(count.max(0) as usize).min(TOUCHES))
            .map(|at| {
                let [nx, ny, depth, px, py] = [0, 1, 2, 3, 4].map(|part| planes[at * 5 + part]);
                Touch { nx, ny, depth, px, py, tag: tags[at] }
            })
            .collect()
    }

    /// How much of the move `along` the same capsule can make before it meets something:
    /// 0 to 1.
    pub(crate) fn sweep(
        &self,
        at: (f32, f32),
        half: f32,
        radius: f32,
        along: (f32, f32),
        filter: Filter,
    ) -> f32 {
        // SAFETY: numbers on a live world ("Handles").
        unsafe {
            vp_mover_cast(
                self.world,
                at.0,
                at.1,
                half,
                radius,
                along.0,
                along.1,
                filter.category,
                filter.mask,
            )
        }
    }
}

impl Drop for Space {
    fn drop(&mut self) {
        let _one_at_a_time = WORLDS.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: the one place a world is destroyed, once ("Handles"), under the lock
        // that `Space::new` explains.
        unsafe { vp_world_destroy(self.world) };
    }
}

/// The cosine and the sine of an angle in radians, with the same bits on every machine:
/// Box2D's own approximation, which is what it turns bodies with.
pub(crate) fn cos_sin(radians: f32) -> (f32, f32) {
    let mut out = [0.0_f32; 2];
    // SAFETY: `vp_cos_sin` writes two floats ("Arrays") and touches no world.
    unsafe { vp_cos_sin(radians, out.as_mut_ptr()) };
    (out[0], out[1])
}

// The byte forms of what a moment of the simulation holds of these: see `sim/keep.rs`.

// A handle is written without its world's slot, which is the space's own: a space it
// is read into makes it its own (`Space::own`).
impl frost_core::bytes::Bytes for Body {
    fn put(&self, w: &mut frost_core::bytes::Writer) {
        w.put(&(self.0 & !Space::SLOT));
    }
    fn take(r: &mut frost_core::bytes::Reader<'_>) -> Result<Self, frost_core::bytes::BytesError> {
        Ok(Body(r.take()?))
    }
}

impl frost_core::bytes::Bytes for Joint {
    fn put(&self, w: &mut frost_core::bytes::Writer) {
        w.put(&(self.0 & !Space::SLOT));
    }
    fn take(r: &mut frost_core::bytes::Reader<'_>) -> Result<Self, frost_core::bytes::BytesError> {
        Ok(Joint(r.take()?))
    }
}

frost_core::bytes_struct!(Link { kind, numbers, limit, collide });
frost_core::bytes_struct!(Motion { x, y, angle, vx, vy, spin });

impl frost_core::bytes::Bytes for Form {
    fn put(&self, w: &mut frost_core::bytes::Writer) {
        match self {
            Form::Box(a, b) => {
                w.put(&0_u8);
                w.put(&(*a, *b));
            }
            Form::Circle(a) => {
                w.put(&1_u8);
                w.put(a);
            }
            Form::Capsule(a) => {
                w.put(&2_u8);
                w.put(a);
            }
            Form::Polygon(a) => {
                w.put(&3_u8);
                w.put(a);
            }
            Form::Segment(a) => {
                w.put(&4_u8);
                w.put(a);
            }
        }
    }
    fn take(r: &mut frost_core::bytes::Reader<'_>) -> Result<Self, frost_core::bytes::BytesError> {
        Ok(match r.take::<u8>()? {
            0 => {
                let (a, b) = r.take()?;
                Form::Box(a, b)
            }
            1 => Form::Circle(r.take()?),
            2 => Form::Capsule(r.take()?),
            3 => Form::Polygon(r.take()?),
            4 => Form::Segment(r.take()?),
            n => return Err(frost_core::bytes::BytesError(format!("{n} is no shape"))),
        })
    }
}
