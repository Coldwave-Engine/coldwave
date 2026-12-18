//! The calls into `jolt.cpp`, which is the only code that touches Jolt. Beside `ffi.rs`
//! (Box2D's), this file is the crate's only `unsafe`: every function here is safe to
//! call, and takes and returns plain numbers, so nothing of Jolt's is visible past it.
//!
//! Why each call is sound comes down to the same few facts, said once here and pointed
//! to from each block:
//!
//! - **The handle.** A [`Space`] holds the one pointer `vj_space_create` returned and
//!   gives it back once, to `vj_space_destroy`, in its `Drop`. The pointer is never
//!   copied out of it, so no call can name a space that is gone.
//! - **Body numbers.** Jolt asserts nothing in our build and would read past its table
//!   for a number that names no body. A [`Space`] therefore keeps which numbers name a
//!   body (`made`), every call that takes one checks it first, a number is made only when
//!   free and below [`MOST_BODIES`], and only [`Space::destroy`] frees one.
//! - **Arrays.** Every pointer comes from an array that lives for the length of the
//!   call, of the length the function's comment in `jolt.cpp` gives. The C++ side reads
//!   or writes no more than that and keeps no pointer.
//! - **Threads.** A `Space` is not `Send` or `Sync` (it holds a raw pointer), and Jolt's
//!   step runs its jobs inside the call, so nothing here runs beside anything else. The
//!   jobs a step hands to the program's pool (`ffi::hand_job`) are each waited for before
//!   [`Space::step`] returns, so none outlives the step, nor the space.
#![allow(unsafe_code)]

use std::ffi::{c_int, c_void};

use crate::ffi::Unfinished;
use crate::sim3d::Link;

extern "C" {
    fn vj_space_create(
        gravity_x: f32,
        gravity_y: f32,
        gravity_z: f32,
        most_bodies: u32,
        threads: u32,
        hand: Option<crate::ffi::Hand>,
        handed: *mut c_void,
    ) -> *mut c_void;
    fn vj_space_destroy(space: *mut c_void);
    fn vj_space_work(space: *mut c_void) -> u32;
    fn vj_space_step(space: *mut c_void, dt: f32, collisions: c_int, threads: c_int) -> u32;
    fn vj_space_awake(space: *mut c_void) -> c_int;
    fn vj_space_touched(space: *mut c_void, out: *mut u32, capacity: c_int) -> c_int;
    fn vj_space_ray(
        space: *mut c_void,
        from: *const f32,
        along: *const f32,
        mask: u32,
        numbers: *mut u32,
        met: *mut f32,
        capacity: c_int,
    ) -> c_int;
    fn vj_space_cast(
        space: *mut c_void,
        shape: c_int,
        size: *const f32,
        centre: *const f32,
        along: *const f32,
        mask: u32,
        skip: u32,
        numbers: *mut u32,
        met: *mut f32,
        capacity: c_int,
    ) -> c_int;
    fn vj_space_overlap(
        space: *mut c_void,
        shape: c_int,
        size: *const f32,
        centre: *const f32,
        mask: u32,
        skip: u32,
        numbers: *mut u32,
        capacity: c_int,
    ) -> c_int;
    fn vj_body_mass(space: *mut c_void, number: u32, out: *mut f32) -> c_int;
    fn vj_space_save(space: *mut c_void) -> c_int;
    fn vj_joint_create(
        space: *mut c_void,
        number: u32,
        to: u32,
        from: u32,
        kind: c_int,
        numbers: *const f32,
        limit: c_int,
        collide: c_int,
    ) -> c_int;
    fn vj_joint_drive(space: *mut c_void, number: u32, motor: *const f32);
    fn vj_joint_state(space: *mut c_void, number: u32, out: *mut f32) -> c_int;
    fn vj_joint_frames(space: *mut c_void, number: u32, out: *mut u8, capacity: c_int) -> c_int;
    fn vj_joint_again(
        space: *mut c_void,
        number: u32,
        to: u32,
        from: u32,
        frames: *const u8,
        size: c_int,
        collide: c_int,
    ) -> c_int;
    fn vj_joint_points(space: *mut c_void, number: u32, out: *mut f32) -> c_int;
    fn vj_joint_destroy(space: *mut c_void, number: u32);
    fn vj_vehicle_create(
        space: *mut c_void,
        number: u32,
        body: u32,
        numbers: *const f32,
        drive: c_int,
    ) -> c_int;
    fn vj_vehicle_drive(space: *mut c_void, number: u32, driver: *const f32, woke: c_int);
    fn vj_vehicle_get(space: *mut c_void, number: u32, out: *mut f32) -> c_int;
    fn vj_vehicle_destroy(space: *mut c_void, number: u32);
    fn vj_mover_create(
        space: *mut c_void,
        number: u32,
        tag: u64,
        size: *const f32,
        at: *const f32,
        stuff: *const f32,
        layer: u32,
        mask: u32,
    ) -> c_int;
    fn vj_mover_walk(
        space: *mut c_void,
        number: u32,
        velocity: *const f32,
        dt: f32,
        step: f32,
        fell: f32,
        out: *mut f32,
    );
    fn vj_mover_place(space: *mut c_void, number: u32, at: *const f32);
    fn vj_mover_reshape(space: *mut c_void, number: u32, size: *const f32, stuff: *const f32) -> c_int;
    fn vj_mover_destroy(space: *mut c_void, number: u32);
    fn vj_space_saved(space: *mut c_void, out: *mut u8);
    fn vj_space_restore(space: *mut c_void, state: *const u8, size: c_int) -> c_int;
    fn vj_body_awake(space: *mut c_void, number: u32) -> c_int;
    fn vj_body_create(
        space: *mut c_void,
        number: u32,
        tag: u64,
        kind: c_int,
        shape: c_int,
        size: *const f32,
        pose: *const f32,
        motion: *const f32,
        stuff: *const f32,
        flags: c_int,
        layer: u32,
        mask: u32,
        heights: *const f32,
        points: *const f32,
        count: u32,
        corners: *const u32,
    ) -> c_int;
    fn vj_body_destroy(space: *mut c_void, number: u32);
    fn vj_body_get(space: *mut c_void, number: u32, out: *mut f32);
    fn vj_body_set_pose(space: *mut c_void, number: u32, pose: *const f32);
    fn vj_body_set_motion(space: *mut c_void, number: u32, motion: *const f32);
}

/// The most bodies one space holds at once.
pub(crate) const MOST_BODIES: u32 = 65_536;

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

/// A body's shape, in metres about its body's centre, standing along y.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Form {
    /// A box by its three half extents.
    Box([f32; 3]),
    /// A ball by its radius.
    Sphere(f32),
    /// A capsule by its radius and half the length of its straight middle.
    Capsule(f32, f32),
    /// A cylinder by its radius and half its height.
    Cylinder(f32, f32),
    /// A height field: the ground at this place in the space's grounds, made static (shape
    /// 4 of `vj_body_create`: its samples a side and their spacing along x and z, and its
    /// heights, rows from -z; Jolt's blocks of 2 by 2 keep each height to 8 bits within its
    /// block, and split each cell from (x, z) to (x + 1, z + 1)).
    Ground(u32),
    /// The triangles of the space's model with this key ([`Model::key`]), its corners
    /// times this scale (shape 5 of `vj_body_create`): it never moves but kinematically.
    Mesh(u64, [f32; 3]),
    /// The convex hull of the corners of the space's model with this key, times this
    /// scale (shape 6 of `vj_body_create`).
    Hull(u64, [f32; 3]),
}

impl Form {
    /// The shape's number and three sizes, as `vj_body_create` takes them.
    fn numbers(self) -> (c_int, [f32; 3]) {
        match self {
            Form::Box(half) => (0, half),
            Form::Sphere(radius) => (1, [radius, 0.0, 0.0]),
            Form::Capsule(radius, half) => (2, [radius, half, 0.0]),
            Form::Cylinder(radius, half) => (3, [radius, half, 0.0]),
            Form::Ground(at) => (4, [at as f32, 0.0, 0.0]),
            Form::Mesh(_, scale) => (5, scale),
            Form::Hull(_, scale) => (6, scale),
        }
    }
}

/// The unturned shape a question moves or places, in metres, standing along y.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Probe {
    /// A box by its three half extents.
    Box([f32; 3]),
    /// A ball by its radius.
    Sphere(f32),
    /// A capsule by its radius and half the length of its straight middle.
    Capsule(f32, f32),
}

impl Probe {
    /// The shape's number and three sizes, as `vj_space_cast` takes them.
    fn numbers(self) -> (c_int, [f32; 3]) {
        match self {
            Probe::Box(half) => (0, half),
            Probe::Sphere(radius) => (1, [radius, 0.0, 0.0]),
            Probe::Capsule(radius, half) => (2, [radius, half, 0.0]),
        }
    }
}

/// Where a body is and how it moves, in metres and radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Motion {
    /// The place: x, y, z.
    pub(crate) at: [f32; 3],
    /// The turn, a quaternion: x, y, z, w.
    pub(crate) turn: [f32; 4],
    /// The velocity: x, y, z.
    pub(crate) speed: [f32; 3],
    /// The turning speed about x, y and z, in radians a second.
    pub(crate) spin: [f32; 3],
}

impl Motion {
    fn pose(&self) -> [f32; 7] {
        let ([x, y, z], [a, b, c, d]) = (self.at, self.turn);
        [x, y, z, a, b, c, d]
    }

    fn moving(&self) -> [f32; 6] {
        let ([a, b, c], [d, e, f]) = (self.speed, self.spin);
        [a, b, c, d, e, f]
    }
}

/// What a body is made of and how it behaves, besides its shape and where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stuff {
    pub(crate) friction: f32,
    pub(crate) bounce: f32,
    pub(crate) density: f32,
    pub(crate) gravity: f32,
    pub(crate) damping: f32,
    /// It never turns.
    pub(crate) fixed: bool,
    /// Checked along its whole path between two steps.
    pub(crate) bullet: bool,
    /// It stops nothing and only reports what is inside it.
    pub(crate) sensor: bool,
    /// As a sensor, it meets static bodies too.
    pub(crate) senses_all: bool,
    /// The collider's sixteen layer bits.
    pub(crate) layer: u16,
    /// The sixteen bits of the layers it meets.
    pub(crate) mask: u16,
}

/// The body number a joint gives for the world.
pub(crate) const WORLD: u32 = u32::MAX;

/// Marks a vehicle's number among the joints' in [`Space::order`] and in what
/// [`Space::destroy`] returns: Jolt keeps both in one list.
pub(crate) const CAR: u32 = 1 << 31;

/// What a vehicle is made from: see `vj_vehicle_create` in `jolt.cpp` for the fourteen numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Car {
    pub(crate) numbers: [f32; 14],
    /// 0 the front wheels are driven, 1 the back, 2 all four.
    pub(crate) drive: u8,
}

/// A mover after a walk, in metres: see [`Space::walk`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Walked {
    pub(crate) at: [f32; 3],
    /// The part of its move that was its own: what it asked for, less what a wall, a
    /// ceiling or the ground took (what carried it is not in it).
    pub(crate) left: [f32; 3],
    pub(crate) grounded: bool,
    /// A kinematic body is pressed into it.
    pub(crate) pressed: bool,
    /// The number of the body it stands on.
    pub(crate) ground: Option<u32>,
    /// How fast its ground went down in this step: the next walk's `fell`.
    pub(crate) fell: f32,
}

/// One Jolt physics system.
pub(crate) struct Space {
    raw: *mut c_void,
    /// The jobs a step handed to the pool, waited for at its end. Boxed, so the address
    /// `jolt.cpp` keeps stays where it is when the space moves.
    handed: Box<Unfinished>,
    /// How many threads its steps use (`pooled::Split`).
    split: crate::pooled::Split,
    /// Which body numbers are in use.
    made: Vec<bool>,
    /// Which of them are a mover's body.
    movers: Vec<bool>,
    /// The two bodies of each joint number in use: `to`, then `from`.
    joined: Vec<Option<(u32, u32)>>,
    /// The joint numbers in use, and the vehicle numbers with [`CAR`] added, in the order
    /// Jolt keeps its constraints, which its state follows.
    order: Vec<u32>,
    /// The body of each vehicle number in use.
    cars: Vec<Option<u32>>,
    /// The grounds a collider of shape "ground" may be: by name, samples a side, metres
    /// between samples along x and z, and the heights row by row from -z.
    pub(crate) grounds: Vec<(String, u32, [f32; 2], Vec<f32>)>,
    /// The models a collider of shape "mesh" or "hull" may be, each found by its key:
    /// shared with the snapshots that hold a body made of one.
    pub(crate) models: Vec<std::sync::Arc<Model>>,
}

/// A model's corners in metres, x, y, z each, and its triangles, three corners each.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Model {
    /// The name `Mesh.file` gives it.
    pub(crate) name: String,
    /// What a body's [`Form`] finds it by: the hash of its corners and triangles as given
    /// ([`frost_core::Built::hash`]), so a model is the same model wherever it came from,
    /// in every program, and one of other corners another.
    pub(crate) key: u64,
    /// Made from a mesh a script built (a world's), which the space lets go when no body
    /// is made of it; not from a model file the game loaded, which it keeps.
    pub(crate) built: bool,
    pub(crate) points: Vec<[f32; 3]>,
    pub(crate) triangles: Vec<[u32; 3]>,
}

impl Model {
    /// Its corners times `scale`, and its triangles turned round when the scale mirrors
    /// it an odd number of times, so that each still faces out.
    fn scaled(&self, scale: [f32; 3]) -> (Vec<f32>, Vec<u32>) {
        let points = self.points.iter().flat_map(|at| [0, 1, 2].map(|side| at[side] * scale[side])).collect();
        let mirrored = scale.iter().filter(|side| **side < 0.0).count() % 2 == 1;
        let triangles = self
            .triangles
            .iter()
            .flat_map(|&[a, b, c]| if mirrored { [a, c, b] } else { [a, b, c] })
            .collect();
        (points, triangles)
    }
}

impl Space {
    /// The model with this key ([`Model::key`]).
    pub(crate) fn model(&self, key: u64) -> Option<&Model> {
        self.models.iter().find(|model| model.key == key).map(|model| &**model)
    }

    /// A space whose steps of many bodies run their jobs on up to `threads` of the
    /// program's workers as well as the calling thread (0: the calling one alone).
    pub(crate) fn new(gravity: [f32; 3], threads: u32) -> Self {
        let (handed, pool): (Box<Unfinished>, _) = (Box::default(), crate::ffi::pool(threads));
        let into: *const Unfinished = &*handed;
        // SAFETY: plain numbers in, and `hand` with the address of `handed`, which this
        // space owns for as long as the C++ side keeps it (both go in `Drop`); the pointer
        // out is kept and given back once (see the top of this file). Its table has room
        // for MOST_BODIES, below which every number is.
        let raw = unsafe {
            vj_space_create(
                gravity[0],
                gravity[1],
                gravity[2],
                MOST_BODIES,
                threads,
                pool,
                into.cast_mut().cast(),
            )
        };
        let (made, movers, joined, order, cars, grounds, models) = Default::default();
        let split = crate::pooled::Split::new(threads as usize + 1);
        Self { raw, handed, split, made, movers, joined, order, cars, grounds, models }
    }

    /// Whether `number` names a mover of this space.
    fn is_mover(&self, number: u32) -> bool {
        self.movers.get(number as usize).copied().unwrap_or(false)
    }

    fn note(&mut self, number: u32, mover: bool) {
        for table in [&mut self.made, &mut self.movers] {
            if table.len() <= number as usize {
                table.resize(number as usize + 1, false);
            }
        }
        self.made[number as usize] = true;
        self.movers[number as usize] = mover;
    }

    /// Makes a mover whose body is number `number`, with `tag`: an upright capsule of
    /// `radius` and half-middle `half`, at `at`, walking slopes up to `walker[0]` radians,
    /// of `walker[1]` kilograms, pushing with at most `walker[2]` newtons. False as for
    /// [`Space::body`].
    pub(crate) fn mover(
        &mut self,
        number: u32,
        tag: u64,
        size: [f32; 2],
        at: [f32; 3],
        walker: [f32; 3],
        layers: (u16, u16),
    ) -> bool {
        if number >= MOST_BODIES || self.holds(number) {
            return false;
        }
        // SAFETY: the handle is this space's; the number is free and below the table's
        // size (checked above); size has 2 numbers, at 3 and walker 3, as jolt.cpp reads.
        let made = unsafe {
            vj_mover_create(
                self.raw,
                number,
                tag,
                size.as_ptr(),
                at.as_ptr(),
                walker.as_ptr(),
                u32::from(layers.0),
                u32::from(layers.1),
            )
        } == 1;
        if made {
            self.note(number, true);
        }
        made
    }

    /// Walks mover `number` by `velocity` for `dt` seconds, carried by what it stands on,
    /// up and down steps of `step`, keeping to a ground that went down at `fell` in the
    /// last step. None for a number that is not a mover.
    pub(crate) fn walk(
        &mut self,
        number: u32,
        velocity: [f32; 3],
        dt: f32,
        step: f32,
        fell: f32,
    ) -> Option<Walked> {
        if !self.is_mover(number) {
            return None;
        }
        let mut out = [0.0_f32; 10];
        // SAFETY: the number names a mover (checked above); velocity has 3 numbers and
        // out the 10 jolt.cpp writes.
        unsafe { vj_mover_walk(self.raw, number, velocity.as_ptr(), dt, step, fell, out.as_mut_ptr()) };
        let ground = out[8].to_bits();
        Some(Walked {
            at: [out[0], out[1], out[2]],
            left: [out[3], out[4], out[5]],
            grounded: out[6] == 1.0,
            pressed: out[7] == 1.0,
            ground: (ground != u32::MAX).then_some(ground),
            fell: out[9],
        })
    }

    /// Puts mover `number` at `at` at once.
    pub(crate) fn place_mover(&mut self, number: u32, at: [f32; 3]) {
        if self.is_mover(number) {
            // SAFETY: the number names a mover (checked); at has 3 numbers.
            unsafe { vj_mover_place(self.raw, number, at.as_ptr()) };
        }
    }

    /// Gives mover `number` a capsule of `size` and the `walker` numbers of
    /// [`Space::mover`] where it stands: false, and its old ones kept, when the new
    /// capsule would be inside something.
    pub(crate) fn reshape(&mut self, number: u32, size: [f32; 2], walker: [f32; 3]) -> bool {
        // SAFETY: the number names a mover (checked first); size has 2 numbers, walker 3.
        self.is_mover(number)
            && unsafe { vj_mover_reshape(self.raw, number, size.as_ptr(), walker.as_ptr()) } == 1
    }

    /// Whether `number` names a body of this space.
    pub(crate) fn holds(&self, number: u32) -> bool {
        self.made.get(number as usize).copied().unwrap_or(false)
    }

    /// Makes body `number` with `tag`: false when its number is in use or too big, or Jolt refuses it.
    pub(crate) fn body(
        &mut self,
        number: u32,
        tag: u64,
        kind: Kind,
        form: Form,
        at: &Motion,
        stuff: &Stuff,
    ) -> bool {
        if number >= MOST_BODIES || self.holds(number) {
            return false;
        }
        let (shape, size) = form.numbers();
        let (pose, moving) = (at.pose(), at.moving());
        // A ground's numbers are its samples a side and their spacing, its heights its own;
        // a mesh's its triangles' count, and a mesh's and a hull's corners their model's,
        // scaled here.
        let (shape, size, heights) = match form {
            Form::Ground(at) => {
                let Some((_, side, cell, heights)) = self.grounds.get(at as usize) else { return false };
                (shape, [*side as f32, cell[0], cell[1]], heights.as_ptr())
            }
            _ => (shape, size, std::ptr::null()),
        };
        let (points, corners) = match form {
            Form::Mesh(key, scale) | Form::Hull(key, scale) => match self.model(key) {
                Some(model) => model.scaled(scale),
                None => return false,
            },
            _ => (Vec::new(), Vec::new()),
        };
        let size = match form {
            Form::Mesh(..) => [(corners.len() / 3) as f32, 0.0, 0.0],
            _ => size,
        };
        let numbers = [stuff.friction, stuff.bounce, stuff.density, stuff.gravity, stuff.damping];
        let flags = [stuff.fixed, stuff.bullet, stuff.sensor, stuff.senses_all]
            .iter()
            .enumerate()
            .fold(0, |flags, (bit, on)| if *on { flags | 1 << bit } else { flags });
        // SAFETY: the handle is this space's; the number is free and below the table's
        // size (checked above); each array is of the length jolt.cpp reads (see the top):
        // `points` holds three numbers a corner, and every number in `corners`, three a
        // triangle, names one of them (`Sim::set_model` keeps only such triangles).
        let made = unsafe {
            vj_body_create(
                self.raw,
                number,
                tag,
                kind as c_int,
                shape,
                size.as_ptr(),
                pose.as_ptr(),
                moving.as_ptr(),
                numbers.as_ptr(),
                flags,
                u32::from(stuff.layer),
                u32::from(stuff.mask),
                heights,
                points.as_ptr(),
                (points.len() / 3) as u32,
                corners.as_ptr(),
            )
        } == 1;
        if made {
            self.note(number, false);
        }
        made
    }

    /// Removes body `number` and returns the numbers of the joints that held it, and of
    /// the vehicle it was (with [`CAR`] added), which go with it (Jolt keeps neither for a
    /// body that is gone).
    pub(crate) fn destroy(&mut self, number: u32) -> Vec<u32> {
        let mut held: Vec<u32> = self
            .joined
            .iter()
            .enumerate()
            .filter(|(_, ends)| ends.is_some_and(|(to, from)| to == number || from == number))
            .map(|(joint, _)| joint as u32)
            .collect();
        for &joint in &held {
            self.unjoin(joint);
        }
        for car in 0..self.cars.len() as u32 {
            if self.cars[car as usize] == Some(number) {
                self.scrap(car);
                held.push(CAR | car);
            }
        }
        if self.is_mover(number) {
            // SAFETY: the number names a mover of this space (checked above), which takes
            // its body with it.
            unsafe { vj_mover_destroy(self.raw, number) };
            (self.made[number as usize], self.movers[number as usize]) = (false, false);
        } else if self.holds(number) {
            // SAFETY: the number names a body of this space (checked above).
            unsafe { vj_body_destroy(self.raw, number) };
            self.made[number as usize] = false;
        }
        held
    }

    /// The two bodies of joint `number`, if it is one: `to`, then `from`.
    pub(crate) fn joint(&self, number: u32) -> Option<(u32, u32)> {
        self.joined.get(number as usize).copied().flatten()
    }

    /// Whether a joint's two ends are bodies of this space or the world, and not one.
    fn ends(&self, to: u32, from: u32) -> bool {
        (to == WORLD || self.holds(to)) && self.holds(from) && to != from
    }

    fn note_joint(&mut self, number: u32, ends: (u32, u32)) {
        if self.joined.len() <= number as usize {
            self.joined.resize(number as usize + 1, None);
        }
        self.joined[number as usize] = Some(ends);
        self.order.push(number);
    }

    /// The joint numbers, and the vehicle numbers with [`CAR`] added, in the order Jolt
    /// keeps its constraints.
    pub(crate) fn order(&self) -> &[u32] {
        &self.order
    }

    /// Jolt moves its last constraint into the place of one removed: so does this.
    fn out_of_order(&mut self, entry: u32) {
        if let Some(at) = self.order.iter().position(|&kept| kept == entry) {
            self.order.swap_remove(at);
        }
    }

    /// The body vehicle `number` is, if it is one.
    pub(crate) fn car(&self, number: u32) -> Option<u32> {
        self.cars.get(number as usize).copied().flatten()
    }

    /// Makes vehicle `number` (free, below [`CAR`]) of body `body`: false when the number
    /// is in use, the body is none of this space's or is not a dynamic one.
    pub(crate) fn build(&mut self, number: u32, body: u32, car: &Car) -> bool {
        if number >= CAR || self.car(number).is_some() || !self.holds(body) || self.is_mover(body) {
            return false;
        }
        // SAFETY: the handle is this space's, the body is one of it (checked above), the
        // number is free, and the array has the 14 numbers read.
        let made = unsafe {
            vj_vehicle_create(self.raw, number, body, car.numbers.as_ptr(), c_int::from(car.drive))
        } == 1;
        if made {
            if self.cars.len() <= number as usize {
                self.cars.resize(number as usize + 1, None);
            }
            self.cars[number as usize] = Some(body);
            self.order.push(CAR | number);
        }
        made
    }

    /// Tells vehicle `number` what its driver does (forward, right, brake, handbrake) and the most it
    /// steers, in radians. `woke`: it is something new, which wakes a sleeping car.
    pub(crate) fn steer(&mut self, number: u32, driver: [f32; 5], woke: bool) {
        if self.car(number).is_some() {
            // SAFETY: the vehicle is this space's (checked); driver has the 5 numbers read.
            unsafe { vj_vehicle_drive(self.raw, number, driver.as_ptr(), c_int::from(woke)) };
        }
    }

    /// Vehicle `number` now: see `vj_vehicle_get` in `jolt.cpp` for the 35 numbers.
    pub(crate) fn driven(&self, number: u32) -> Option<[f32; 35]> {
        self.car(number)?;
        let mut out = [0.0; 35];
        // SAFETY: the vehicle is this space's (checked); out has the 35 numbers written.
        (unsafe { vj_vehicle_get(self.raw, number, out.as_mut_ptr()) } == 1).then_some(out)
    }

    /// Removes vehicle `number`, if it is one.
    pub(crate) fn scrap(&mut self, number: u32) {
        if self.car(number).is_some() {
            // SAFETY: the vehicle is this space's (checked).
            unsafe { vj_vehicle_destroy(self.raw, number) };
            self.cars[number as usize] = None;
            self.out_of_order(CAR | number);
        }
    }

    /// Makes joint `number` (free) from `to` to `from` where the bodies are now: false
    /// when the number is in use or an end is not a body.
    pub(crate) fn join(&mut self, number: u32, to: u32, from: u32, link: &Link) -> bool {
        if self.joint(number).is_some() || !self.ends(to, from) {
            return false;
        }
        // SAFETY: the handle is this space's, both ends are bodies of it or the world
        // (checked above), the number is free, and the array has the 17 numbers read.
        let made = unsafe {
            vj_joint_create(
                self.raw,
                number,
                to,
                from,
                c_int::from(link.kind),
                link.numbers.as_ptr(),
                c_int::from(link.limit),
                c_int::from(link.collide),
            )
        } == 1;
        if made {
            self.note_joint(number, (to, from));
        }
        made
    }

    /// What joint `number` is made of in its bodies' own frames, and the turn between them
    /// it was made at, to make the very same joint again with [`Space::rejoin`]: bytes only
    /// `jolt.cpp` reads.
    pub(crate) fn frames(&self, number: u32) -> Vec<u8> {
        if self.joint(number).is_none() {
            return Vec::new();
        }
        // SAFETY: the joint is this space's (checked); a null array of capacity 0 is
        // written nothing, then an array of the size returned is filled.
        let size = unsafe { vj_joint_frames(self.raw, number, std::ptr::null_mut(), 0) };
        let mut frames = vec![0_u8; size.max(0) as usize];
        // SAFETY: as above.
        unsafe { vj_joint_frames(self.raw, number, frames.as_mut_ptr(), size) };
        frames
    }

    /// Makes joint `number` again from what [`Space::frames`] gave, here or in another
    /// space of the same game: false when it cannot be.
    pub(crate) fn rejoin(&mut self, number: u32, to: u32, from: u32, frames: &[u8], collide: bool) -> bool {
        if self.joint(number).is_some() || !self.ends(to, from) {
            return false;
        }
        let size = c_int::try_from(frames.len()).unwrap_or(c_int::MAX);
        // SAFETY: as for `join`; jolt.cpp reads at most `size` bytes of the array and
        // refuses what is not a joint's description.
        let made = unsafe {
            vj_joint_again(self.raw, number, to, from, frames.as_ptr(), size, c_int::from(collide))
        } == 1;
        if made {
            self.note_joint(number, (to, from));
        }
        made
    }

    /// Drives joint `number`'s motor: the five numbers of `vj_joint_drive` in `jolt_joints.h`.
    pub(crate) fn drive(&mut self, number: u32, motor: &[f32; 5]) {
        if self.joint(number).is_some() {
            // SAFETY: the joint is this space's (checked); the array has the 5 numbers read.
            unsafe { vj_joint_drive(self.raw, number, motor.as_ptr()) };
        }
    }

    /// Joint `number` as the last step left it: the seven numbers of `vj_joint_state` there.
    pub(crate) fn joint_state(&self, number: u32) -> Option<[f32; 7]> {
        self.joint(number)?;
        let mut out = [0.0; 7];
        // SAFETY: the joint is this space's (checked); out has the 7 numbers written.
        (unsafe { vj_joint_state(self.raw, number, out.as_mut_ptr()) } == 1).then_some(out)
    }

    /// Where joint `number` holds its `to` end and its `from` end, then its axis (metres, world frame).
    pub(crate) fn joint_points(&self, number: u32) -> Option<[f32; 9]> {
        self.joint(number)?;
        let mut out = [0.0; 9];
        // SAFETY: the joint is this space's (checked); out has the 9 numbers written.
        (unsafe { vj_joint_points(self.raw, number, out.as_mut_ptr()) } == 1).then_some(out)
    }

    /// Removes joint `number`, if it is one.
    pub(crate) fn unjoin(&mut self, number: u32) {
        if self.joint(number).is_some() {
            // SAFETY: the joint is this space's (checked).
            unsafe { vj_joint_destroy(self.raw, number) };
            self.joined[number as usize] = None;
            self.out_of_order(number);
        }
    }

    /// Where body `number` is and how it moves; all zeros for a number that is not a body.
    pub(crate) fn motion(&self, number: u32) -> Motion {
        if !self.holds(number) {
            return Motion::default();
        }
        let mut out = [0.0; 13];
        // SAFETY: the number names a body (checked above); out has the 13 numbers written.
        unsafe { vj_body_get(self.raw, number, out.as_mut_ptr()) };
        let [x, y, z, a, b, c, d, vx, vy, vz, sx, sy, sz] = out;
        Motion { at: [x, y, z], turn: [a, b, c, d], speed: [vx, vy, vz], spin: [sx, sy, sz] }
    }

    /// Puts body `number` at the place and turn of `at`.
    pub(crate) fn set_pose(&mut self, number: u32, at: &Motion) {
        if self.holds(number) {
            let pose = at.pose();
            // SAFETY: the number names a body (checked above); pose has 7 numbers.
            unsafe { vj_body_set_pose(self.raw, number, pose.as_ptr()) };
        }
    }

    /// Gives a moving body `number` the velocity and turning speed of `at`.
    pub(crate) fn set_motion(&mut self, number: u32, at: &Motion) {
        if self.holds(number) {
            let moving = at.moving();
            // SAFETY: the number names a body (checked above); moving has 6 numbers.
            unsafe { vj_body_set_motion(self.raw, number, moving.as_ptr()) };
        }
    }

    /// Moves everything by one step of `dt` seconds, checked for collisions `collisions` times inside it.
    pub(crate) fn step(&mut self, dt: f32, collisions: u32) -> u32 {
        // SAFETY: the handle is this space's; plain numbers in and out.
        let threads = self.split.next(unsafe { vj_space_work(self.raw) } as usize, crate::pooled::PER_3D);
        let _awake = crate::pooled::hold(threads);
        // SAFETY: as above.
        let moved =
            unsafe { vj_space_step(self.raw, dt, collisions.clamp(1, 16) as c_int, threads as c_int) };
        crate::ffi::finish_jobs(&self.handed);
        moved
    }

    /// How many bodies Jolt moves in its next step: those that do not sleep.
    pub(crate) fn awake(&self) -> usize {
        // SAFETY: the handle is this space's.
        unsafe { vj_space_awake(self.raw) as usize }
    }

    /// Whether body `number` moves in the next step: false asleep, static or no body.
    pub(crate) fn is_awake(&self, number: u32) -> bool {
        // SAFETY: the number names a body of this space (checked first).
        self.holds(number) && unsafe { vj_body_awake(self.raw, number) } == 1
    }

    /// Every pair of bodies the last step found touching, by number, the lower first,
    /// into `pairs`, in Jolt's order and as often as Jolt said so.
    pub(crate) fn touched(&self, pairs: &mut Vec<(u32, u32)>) {
        pairs.clear();
        // SAFETY: a null array of capacity 0 is written nothing; the count comes back.
        let count = unsafe { vj_space_touched(self.raw, std::ptr::null_mut(), 0) };
        let mut numbers = vec![0_u32; count.max(0) as usize];
        // SAFETY: the array holds `count` numbers, which is what is written.
        unsafe { vj_space_touched(self.raw, numbers.as_mut_ptr(), count) };
        pairs.extend(numbers.as_chunks::<2>().0.iter().map(|pair| (pair[0], pair[1])));
    }

    /// Every solid body the ray from `from` along `along` goes into, on a layer of `mask`:
    /// its number, how far along (0 to 1) and the surface's direction there. In Jolt's
    /// order, which the caller must not depend on. In metres.
    pub(crate) fn ray(&self, from: [f32; 3], along: [f32; 3], mask: u16) -> Vec<(u32, f32, [f32; 3])> {
        let (mut numbers, mut met) = (vec![0_u32; 8], vec![0.0_f32; 32]);
        loop {
            let capacity = numbers.len() as c_int;
            // SAFETY: the handle is this space's; `from` and `along` hold three numbers,
            // and at most `capacity` numbers and 4 * `capacity` numbers are written.
            let count = unsafe {
                vj_space_ray(
                    self.raw,
                    from.as_ptr(),
                    along.as_ptr(),
                    u32::from(mask),
                    numbers.as_mut_ptr(),
                    met.as_mut_ptr(),
                    capacity,
                )
            }
            .max(0) as usize;
            if count <= numbers.len() {
                let hits = numbers[..count].iter().zip(met.as_chunks::<4>().0);
                return hits.map(|(&number, &[fraction, x, y, z])| (number, fraction, [x, y, z])).collect();
            }
            numbers.resize(count, 0);
            met.resize(count * 4, 0.0);
        }
    }

    /// Every solid body but body `skip` (`u32::MAX`: none) the unturned shape `probe` centred
    /// on `centre` meets moved by `along`, on a layer of `mask`: its number, the fraction of
    /// the move made first, where they touch and the surface's direction there. Jolt's order.
    pub(crate) fn cast(
        &self,
        probe: Probe,
        centre: [f32; 3],
        along: [f32; 3],
        mask: u16,
        skip: u32,
    ) -> Vec<(u32, f32, [f32; 3], [f32; 3])> {
        let (mut numbers, mut met) = (vec![0_u32; 8], vec![0.0_f32; 56]);
        loop {
            let capacity = numbers.len() as c_int;
            let (shape, size) = probe.numbers();
            // SAFETY: the handle is this space's; size, centre and along hold three numbers,
            // and at most `capacity` numbers and 7 * `capacity` numbers are written.
            let count = unsafe {
                vj_space_cast(
                    self.raw,
                    shape,
                    size.as_ptr(),
                    centre.as_ptr(),
                    along.as_ptr(),
                    u32::from(mask),
                    skip,
                    numbers.as_mut_ptr(),
                    met.as_mut_ptr(),
                    capacity,
                )
            }
            .max(0) as usize;
            if count <= numbers.len() {
                let hits = numbers[..count].iter().zip(met.as_chunks::<7>().0);
                return hits
                    .map(|(&number, row)| {
                        (number, row[0], [row[1], row[2], row[3]], [row[4], row[5], row[6]])
                    })
                    .collect();
            }
            numbers.resize(count, 0);
            met.resize(count * 7, 0.0);
        }
    }

    /// The solid bodies but body `skip` on a layer of `mask` touching the unturned shape
    /// `probe` centred on `centre`, as often as Jolt finds each. Metres.
    pub(crate) fn overlap(&self, probe: Probe, centre: [f32; 3], mask: u16, skip: u32) -> Vec<u32> {
        let mut numbers = vec![0_u32; 16];
        loop {
            let capacity = numbers.len() as c_int;
            let (shape, size) = probe.numbers();
            // SAFETY: the handle is this space's; size and centre hold three numbers, and
            // at most `capacity` numbers are written.
            let count = unsafe {
                vj_space_overlap(
                    self.raw,
                    shape,
                    size.as_ptr(),
                    centre.as_ptr(),
                    u32::from(mask),
                    skip,
                    numbers.as_mut_ptr(),
                    capacity,
                )
            }
            .max(0) as usize;
            if count <= numbers.len() {
                numbers.truncate(count);
                return numbers;
            }
            numbers.resize(count, 0);
        }
    }

    /// A dynamic body's mass (kilograms), centre of mass (metres) and inverse inertia about
    /// it in the world's axes, row by row; None for any other body or number.
    pub(crate) fn mass(&self, number: u32) -> Option<(f32, [f32; 3], [f32; 9])> {
        if !self.holds(number) {
            return None;
        }
        let mut out = [0.0_f32; 13];
        // SAFETY: the number names a body of this space (checked above); out has the 13
        // numbers jolt.cpp writes.
        let dynamic = unsafe { vj_body_mass(self.raw, number, out.as_mut_ptr()) } == 1;
        let turning = std::array::from_fn(|at| out[4 + at]);
        dynamic.then_some((out[0], [out[1], out[2], out[3]], turning))
    }

    /// Everything a step changes, as Jolt saves it: to put back with [`Space::put_back`].
    pub(crate) fn image(&self) -> Vec<u8> {
        // SAFETY: the handle is this space's; the size comes back, then exactly that many
        // bytes are copied into an array of that size.
        let size = unsafe { vj_space_save(self.raw) };
        let mut image = vec![0_u8; size.max(0) as usize];
        // SAFETY: as above.
        unsafe { vj_space_saved(self.raw, image.as_mut_ptr()) };
        image
    }

    /// Puts back an image [`Space::image`] made of a space with the same bodies, by
    /// number and shape, and the same joints and vehicles in the same order. False when Jolt finds
    /// the image is not of such a space.
    pub(crate) fn put_back(&mut self, image: &[u8]) -> bool {
        let size = c_int::try_from(image.len()).unwrap_or(c_int::MAX);
        // SAFETY: the handle is this space's; Jolt reads at most `size` bytes of the
        // array, and checks what it reads against the bodies it has.
        unsafe { vj_space_restore(self.raw, image.as_ptr(), size) == 1 }
    }
}

impl Drop for Space {
    fn drop(&mut self) {
        // SAFETY: the handle is this space's and is given back here only (see the top).
        unsafe { vj_space_destroy(self.raw) };
    }
}
