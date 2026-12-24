//! The game's physics, 2D or 3D, as the rest of the session sees it: one part that
//! declares, steps, keeps and puts back whichever simulation the game has.

use frost_core::{World, WorldError};

use crate::error::RemoteError;
use crate::project::Project;

/// The game's physics: 2D (Box2D) or, in a 3D game (`space = "3d"`), 3D (Jolt). A program built without the `physics` feature (or
/// `physics3d`, for a 3D game) declares none of its components, so a scene that names one
/// is refused by name.
pub(crate) struct Physics {
    /// None in a game with nothing for it to do: its components are not declared.
    #[cfg(feature = "physics")]
    pub(super) sim: Option<frost_physics::Physics>,
    /// The same for a 3D game.
    #[cfg(feature = "physics3d")]
    space: Option<frost_physics::Physics3d>,
    /// How many worker threads a 3D game's physics asks for (`[physics] threads`); 0 in
    /// any other game.
    threads: u32,
    /// Whether the game is a 3D one with a `[navigation]` table: it has a mesh paths are
    /// found on, in a program built with `nav3d`.
    pub(crate) navigated: bool,
    /// What the parents were last checked at (`parents::Watch`).
    parents: crate::parents::Watch,
    /// Inside a `world.apply`: its writes of a scale are held to [`Physics::scaled`]
    /// together at its end, so three of them can scale a ball evenly.
    #[cfg(feature = "protocol")]
    pub(crate) batch: bool,
}

impl crate::Session {
    /// Whether the game finds paths in 3D: a 3D game whose project file has a
    /// `[navigation]` table. `frost export` builds 3D navigation into such a game's player.
    pub fn uses_3d_navigation(&self) -> bool {
        self.game.physics.navigated
    }

    /// How many worker threads the game's 3D physics asks for (`[physics] threads`; 0 in a
    /// game without 3D physics). `frost export web` builds a threaded player beside the
    /// plain one for a game that asks for some.
    pub fn physics_threads(&self) -> u32 {
        self.game.physics.threads
    }
}

impl Physics {
    /// Declares the physics components and events on `world`, if the game uses them.
    pub(crate) fn new(world: &mut World, project: &Project, used: bool) -> Result<Self, WorldError> {
        let set = project.physics;
        let three = project.space == frost_core::Space::Three;
        let (plane, space) = (used && !three, used && three);
        let _ = (&world, &set, plane, space);
        Ok(Self {
            threads: if space { set.threads } else { 0 },
            navigated: space && set.navigated,
            parents: Default::default(),
            #[cfg(feature = "protocol")]
            batch: false,
            #[cfg(feature = "physics")]
            sim: match plane {
                true => {
                    let [x, y, _] = set.gravity;
                    let settings =
                        frost_physics::Settings { gravity: (x, y), unit: set.unit, substeps: set.substeps };
                    let mut sim = frost_physics::Physics::new(world, settings)?;
                    let (cell, radius, budget) = set.nav;
                    sim.set_navigation(frost_physics::NavSettings { cell, radius, budget });
                    Some(sim)
                }
                false => None,
            },
            #[cfg(feature = "physics3d")]
            space: match space {
                true => {
                    let settings = frost_physics::Settings3d {
                        gravity: set.gravity,
                        unit: set.unit,
                        substeps: set.substeps,
                        threads: set.threads,
                    };
                    #[allow(unused_mut)]
                    let mut space = frost_physics::Physics3d::new(world, settings)?;
                    #[cfg(feature = "nav3d")]
                    if set.navigated {
                        let ((cell, radius, budget), (height, climb, slope)) = (set.nav, set.agent);
                        space.set_navigation(frost_physics::NavSettings3d {
                            cell,
                            radius,
                            height,
                            climb,
                            slope,
                            budget,
                        });
                    }
                    Some(space)
                }
                false => None,
            },
        })
    }

    /// What the scripts and a `Follow` may ask the simulation (a ray, and in 2D a box's
    /// cast and what it touches): None in a game with no physics.
    pub(crate) fn queries(&self) -> Option<std::rc::Rc<dyn frost_core::Queries>> {
        #[cfg(feature = "physics3d")]
        if let Some(space) = &self.space {
            return Some(space.queries());
        }
        #[cfg(feature = "physics")]
        if let Some(sim) = &self.sim {
            return Some(sim.queries());
        }
        None
    }

    /// Carries 3D movers with what moved under them after the physics (`Physics3d::carry`).
    pub(crate) fn carry(&mut self, world: &mut World) {
        let _ = world;
        #[cfg(feature = "physics3d")]
        if let Some(space) = self.space.as_mut() {
            space.carry(world);
        }
    }

    /// Makes the bodies the world describes without stepping, so a mistake in one is
    /// found when the scene is loaded and a script's first question has an answer.
    pub(crate) fn settle(&mut self, world: &World) -> Result<(), RemoteError> {
        let _ = world;
        #[cfg(feature = "physics3d")]
        if let Some(space) = self.space.as_mut() {
            return space.settle(world).map_err(RemoteError::Physics).and_then(|()| cars(space, world));
        }
        #[cfg(feature = "physics")]
        if let Some(sim) = self.sim.as_mut() {
            return sim.settle(world).map_err(RemoteError::Physics);
        }
        Ok(())
    }

    /// Refuses a world in which a collider cannot take its thing's scale (`E0471`), as
    /// the next step would: asked by a client's write of a scale before it is kept.
    /// Nothing is refused in a game with no physics.
    #[cfg(feature = "protocol")]
    pub(crate) fn scaled(&self, world: &World) -> Result<(), RemoteError> {
        let _ = world;
        #[cfg(any(feature = "physics", feature = "physics3d"))]
        if let Some(error) = self.simulated().then(|| frost_physics::unscalable(world)).flatten() {
            return Err(RemoteError::Physics(error));
        }
        Ok(())
    }

    /// Whether the game has a simulation, 2D or 3D.
    #[cfg(feature = "protocol")]
    pub(crate) fn simulated(&self) -> bool {
        let has = false;
        #[cfg(feature = "physics")]
        let has = has || self.sim.is_some();
        #[cfg(feature = "physics3d")]
        let has = has || self.space.is_some();
        has
    }

    /// Moves the bodies by one fixed step and sends what touched as events: not when a
    /// body or a node was put under a placed parent since the last step.
    pub(crate) fn step(&mut self, world: &mut World, seconds: f32) -> Result<(), RemoteError> {
        self.parents.check(world)?;
        let _ = seconds;
        #[cfg(feature = "physics3d")]
        if let Some(space) = self.space.as_mut() {
            let stepped = space.step(world, seconds).map_err(RemoteError::Physics);
            return stepped.and_then(|()| cars(space, world));
        }
        #[cfg(feature = "physics")]
        if let Some(sim) = self.sim.as_mut() {
            return sim.step(world, seconds).map_err(RemoteError::Physics);
        }
        Ok(())
    }

    /// The simulation as it stands between two steps: what the world does not hold of it.
    #[cfg(feature = "net")]
    pub(crate) fn keep(&self) -> KeptPhysics {
        KeptPhysics {
            #[cfg(feature = "physics")]
            sim: self.sim.as_ref().map(frost_physics::Physics::snapshot),
            #[cfg(feature = "physics3d")]
            space: self.space.as_ref().map(frost_physics::Physics3d::snapshot),
        }
    }

    /// Makes the simulation what it was when `kept` was taken from it.
    #[cfg(feature = "net")]
    pub(crate) fn put_back(&mut self, kept: &KeptPhysics) {
        let _ = kept;
        #[cfg(feature = "physics")]
        if let (Some(sim), Some(kept)) = (self.sim.as_mut(), kept.sim.as_ref()) {
            sim.restore(kept);
        }
        #[cfg(feature = "physics3d")]
        if let (Some(space), Some(kept)) = (self.space.as_mut(), kept.space.as_ref()) {
            space.restore(kept);
        }
    }

    /// [`Physics::put_back`] of a moment read from bytes: one that does not fit the
    /// simulation is an error in words, not a panic, and the simulation is then not
    /// whole (the caller drops the game).
    #[cfg(feature = "net")]
    pub(crate) fn try_put_back(&mut self, kept: &KeptPhysics) -> Result<(), String> {
        let _ = kept;
        #[cfg(feature = "physics")]
        if let (Some(sim), Some(kept)) = (self.sim.as_mut(), kept.sim.as_ref()) {
            sim.try_restore(kept)?;
        }
        #[cfg(feature = "physics3d")]
        if let (Some(space), Some(kept)) = (self.space.as_mut(), kept.space.as_ref()) {
            space.try_restore(kept)?;
        }
        Ok(())
    }

    /// Reads a moment's physics from the bytes of its sections, Box2D's (`flat`) and
    /// Jolt's (`deep`): each there exactly when this game has that simulation.
    #[cfg(feature = "net")]
    pub(crate) fn read_kept(&self, flat: Option<&[u8]>, deep: Option<&[u8]>) -> Result<KeptPhysics, String> {
        fn read<T>(
            bytes: &[u8],
            from: fn(&mut frost_core::bytes::Reader<'_>) -> Result<T, frost_core::bytes::BytesError>,
        ) -> Result<T, String> {
            let mut r = frost_core::bytes::Reader::new(bytes);
            let read = from(&mut r).map_err(|error| error.0)?;
            r.done().map_err(|error| error.0)?;
            Ok(read)
        }
        #[cfg(feature = "physics")]
        let has_flat = self.sim.is_some();
        #[cfg(not(feature = "physics"))]
        let has_flat = false;
        #[cfg(feature = "physics3d")]
        let has_deep = self.space.is_some();
        #[cfg(not(feature = "physics3d"))]
        let has_deep = false;
        if flat.is_some() != has_flat || deep.is_some() != has_deep {
            return Err(
                "the moment's physics is not this game's: one has a simulation the other has not".to_owned()
            );
        }
        let _ = (flat, deep, read::<()>);
        Ok(KeptPhysics {
            #[cfg(feature = "physics")]
            sim: flat.map(|bytes| read(bytes, frost_physics::Snapshot::read_from)).transpose()?,
            #[cfg(feature = "physics3d")]
            space: deep.map(|bytes| read(bytes, frost_physics::Snapshot3d::read_from)).transpose()?,
        })
    }

    /// What the simulation did on its own that the author should know of.
    pub(crate) fn warnings(&self) -> Vec<String> {
        #[cfg(feature = "physics3d")]
        if let Some(space) = &self.space {
            return space.warnings();
        }
        #[cfg(feature = "physics")]
        return self.sim.as_ref().map_or_else(Vec::new, frost_physics::Physics::warnings);
        #[cfg(not(feature = "physics"))]
        Vec::new()
    }

    /// How many bodies and joints the simulation holds.
    #[cfg(feature = "protocol")]
    pub(crate) fn sizes(&self) -> (usize, usize) {
        #[cfg(feature = "physics3d")]
        if let Some(space) = &self.space {
            return (space.bodies(), space.joint_count());
        }
        #[cfg(feature = "physics")]
        if let Some(sim) = &self.sim {
            return sim.sizes();
        }
        (0, 0)
    }

    /// Draws the colliders, joints and contacts over a captured picture, given its size
    /// and the game's frame's, and for a 3D game the matrix its meshes were drawn with
    /// (`clip`): see `overlay.rs`.
    /// Nothing in a program built without physics.
    #[cfg(feature = "protocol")]
    pub(crate) fn overlay(
        &self,
        eyes: &frost_core::Eyes,
        rgba: &mut [u8],
        sizes: ((u32, u32), (u32, u32)),
        clip: Option<[f32; 16]>,
    ) {
        #[cfg(feature = "physics3d")]
        if let (Some(space), Some(clip)) = (&self.space, clip) {
            crate::overlay::draw3d(rgba, sizes.0, &clip, &space.wires());
        }
        #[cfg(not(feature = "physics3d"))]
        let _ = clip;
        #[cfg(feature = "physics")]
        if let Some(sim) = &self.sim {
            crate::overlay::draw(eyes, rgba, sizes, &sim.shapes(), &sim.joints(), &sim.contacts());
        }
        #[cfg(not(feature = "physics"))]
        let _ = (eyes, rgba, sizes);
    }

    /// Keeps a ground a 3D game's `Collider` of shape "ground" may be, by its file's name.
    pub(crate) fn set_ground(&mut self, name: &str, ground: &frost_assets::Ground) {
        #[cfg(feature = "physics3d")]
        if let Some(space) = &mut self.space {
            space.set_ground(name, ground.side, ground.size, &ground.heights);
        }
        #[cfg(not(feature = "physics3d"))]
        let _ = (name, ground);
    }

    /// Keeps a model a 3D game's `Collider` of shape "mesh" or "hull" may be, by its file's
    /// name: its corners and its triangles. False in a game with no 3D physics, which keeps
    /// nothing.
    #[cfg(feature = "render")]
    pub(crate) fn set_model(&mut self, name: &str, points: &[[f32; 3]], triangles: &[[u32; 3]]) -> bool {
        #[cfg(feature = "physics3d")]
        if let Some(space) = &mut self.space {
            space.set_model(name, points, triangles);
            return true;
        }
        let _ = (name, points, triangles);
        false
    }

    /// Keeps the model `name` as the physics of the game `before` keeps it, where it does.
    #[cfg(feature = "render")]
    pub(crate) fn take_model(&mut self, name: &str, before: &Self) -> bool {
        #[cfg(feature = "physics3d")]
        if let (Some(space), Some(before)) = (&mut self.space, &before.space) {
            return space.take_model(name, before);
        }
        let _ = (name, before);
        false
    }

    /// Every collider of a 3D game where it is now; none in a 2D one.
    #[cfg(all(feature = "protocol", feature = "physics3d"))]
    pub(crate) fn shapes3d(&self) -> Vec<frost_physics::Shape3d> {
        self.space.as_ref().map(frost_physics::Physics3d::shapes).unwrap_or_default()
    }

    /// Every collider's shape, every point where bodies touch, every joint, then every
    /// vehicle's wheels, as they are now: what `physics.read` answers.
    #[cfg(feature = "protocol")]
    pub(crate) fn drawn(&self) -> [Vec<serde_json::Value>; 4] {
        #[cfg(feature = "physics3d")]
        if let Some(space) = &self.space {
            use crate::commands::id;
            let shapes = space.shapes().into_iter().map(|shape| {
                serde_json::json!({
                    "entity": id(shape.entity),
                    "body": shape.body,
                    "shape": shape.shape,
                    "size": shape.size,
                    "at": shape.at,
                    "turn": shape.turn,
                    "sensor": shape.sensor,
                })
            });
            let joints = space.joints().into_iter().map(|joint| {
                serde_json::json!({
                    "entity": id(joint.entity),
                    "kind": joint.kind,
                    "a": joint.a,
                    "b": joint.b,
                    "axis": joint.axis,
                })
            });
            let vehicles = space.vehicles().into_iter().map(|vehicle| {
                let wheel = |wheel: &frost_core::Wheel3d| {
                    let ([x, y, z], [qx, qy, qz, qw]) = (wheel.at, wheel.turn);
                    serde_json::json!({
                        "x": x, "y": y, "z": z, "qx": qx, "qy": qy, "qz": qz, "qw": qw,
                        "touching": wheel.touching,
                    })
                };
                serde_json::json!({
                    "entity": id(vehicle.entity),
                    "wheels": vehicle.wheels.iter().map(wheel).collect::<Vec<_>>(),
                })
            });
            return [shapes.collect(), Vec::new(), joints.collect(), vehicles.collect()];
        }
        #[cfg(feature = "physics")]
        if let Some(sim) = &self.sim {
            use crate::commands::id;
            use serde_json::json;
            let pair = |(x, y): &(f32, f32)| json!([x, y]);
            let shapes = sim.shapes().into_iter().map(|shape| {
                json!({
                    "entity": id(shape.entity),
                    "body": shape.body,
                    "points": shape.points.iter().map(pair).collect::<Vec<_>>(),
                    "radius": shape.radius,
                    "closed": shape.closed,
                    "sensor": shape.sensor,
                    "one_way": shape.one_way,
                })
            });
            let contacts = sim.contacts().into_iter().map(|contact| {
                json!({
                    "a": id(contact.a),
                    "b": id(contact.b),
                    "at": [contact.x, contact.y],
                    "normal": [contact.nx, contact.ny],
                })
            });
            let joints = sim.joints().into_iter().map(|joint| {
                json!({"entity": id(joint.entity), "kind": joint.kind, "a": pair(&joint.a), "b": pair(&joint.b)})
            });
            return [shapes.collect(), contacts.collect(), joints.collect(), Vec::new()];
        }
        [Vec::new(), Vec::new(), Vec::new(), Vec::new()]
    }
}

/// Refuses the first `Vehicle` the 3D physics could make no car of, in its words: on a
/// body that is not a dynamic one (`E0460`), on a thing with no `Collider` (`E0461`), or
/// made of what a car cannot be (`E0462`). The thing was left without a car.
#[cfg(feature = "physics3d")]
fn cars(space: &frost_physics::Physics3d, world: &World) -> Result<(), RemoteError> {
    let Some((entity, why)) = space.unfit() else { return Ok(()) };
    let code = match why {
        frost_physics::Unfit::Body(_) => "E0460",
        frost_physics::Unfit::NoCollider => "E0461",
        frost_physics::Unfit::Field { .. } => "E0462",
    };
    let called = world
        .name_of(entity)
        .map_or_else(|| format!("e{}.{}", entity.index(), entity.generation()), str::to_owned);
    Err(RemoteError::Vehicle { code, at: None, problem: format!("entity {called} {why}") })
}

#[cfg(feature = "net")]
impl KeptPhysics {
    /// The bytes of Box2D's part (`BOX2`) and Jolt's (`JOLT`) of a moment, each when the
    /// game has that simulation.
    pub(crate) fn sections(&self) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
        #[cfg(feature = "physics")]
        let flat = self.sim.as_ref().map(|sim| {
            let mut w = frost_core::bytes::Writer::new();
            sim.write_into(&mut w);
            w.into_bytes()
        });
        #[cfg(not(feature = "physics"))]
        let flat = None;
        #[cfg(feature = "physics3d")]
        let deep = self.space.as_ref().map(|space| {
            let mut w = frost_core::bytes::Writer::new();
            space.write_into(&mut w);
            w.into_bytes()
        });
        #[cfg(not(feature = "physics3d"))]
        let deep = None;
        (flat, deep)
    }
}

/// One moment of the game's physics: see [`Physics::keep`].
#[cfg(feature = "net")]
#[derive(Clone)]
pub(crate) struct KeptPhysics {
    #[cfg(feature = "physics")]
    /// `None` in a game with no physics.
    sim: Option<frost_physics::Snapshot>,
    #[cfg(feature = "physics3d")]
    /// `None` in a game with no 3D physics.
    space: Option<frost_physics::Snapshot3d>,
}

#[cfg(feature = "net")]
impl KeptPhysics {
    /// About how many bytes it takes to keep.
    pub(crate) fn bytes(&self) -> usize {
        let bytes = 0;
        #[cfg(feature = "physics")]
        let bytes = bytes + self.sim.as_ref().map_or(0, frost_physics::Snapshot::bytes);
        #[cfg(feature = "physics3d")]
        let bytes = bytes + self.space.as_ref().map_or(0, frost_physics::Snapshot3d::bytes);
        bytes
    }

    /// [`KeptPhysics::bytes`] in its two parts: Box2D's (2D) and Jolt's (3D).
    #[cfg(test)]
    pub(crate) fn parts(&self) -> (usize, usize) {
        #[cfg(feature = "physics")]
        let flat = self.sim.as_ref().map_or(0, frost_physics::Snapshot::bytes);
        #[cfg(not(feature = "physics"))]
        let flat = 0;
        #[cfg(feature = "physics3d")]
        let deep = self.space.as_ref().map_or(0, frost_physics::Snapshot3d::bytes);
        #[cfg(not(feature = "physics3d"))]
        let deep = 0;
        (flat, deep)
    }
}

#[cfg(feature = "render")]
impl super::Painter {
    /// Gives `physics` the models a `Collider` of shape "mesh" or "hull" may be ([`held_models`]):
    /// what the game `before` this one worked out of one they share is taken. With none before
    /// (things that come in while it plays), one given already is not worked out again.
    pub(crate) fn give_models(
        &mut self,
        physics: &mut Physics,
        (world, listed): (&World, &[String]),
        before: Option<&crate::game::Game>,
    ) {
        for name in held_models(world, listed) {
            if before.is_none() && self.held.contains(&name) {
                continue;
            }
            let same = before.filter(|before| self.shares_model(&name, &before.painter));
            let given = same.is_some_and(|before| physics.take_model(&name, &before.physics))
                || (self.model_shape(&name))
                    .is_some_and(|(points, triangles)| physics.set_model(&name, &points, &triangles));
            if given && !self.held.contains(&name) {
                self.held.push(name);
            }
        }
    }
}

/// The models a 3D game's physics is given for its colliders of shape "mesh" or "hull":
/// the `Mesh.file` of each thing whose `Collider` is one, then the project's `models`,
/// each once, in that order.
#[cfg(feature = "render")]
fn held_models(world: &World, listed: &[String]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    // A program without 3D has no models ([`frost_gfx::Three`]).
    if frost_gfx::Three::new().is_none() {
        return names;
    }
    let (Some(collider), Some(mesh)) = (world.component("Collider"), world.component("Mesh")) else {
        return names;
    };
    for entity in world.entities(collider).collect::<Vec<_>>() {
        let shaped = matches!(world.get(entity, collider, "shape"), Ok(frost_core::Value::Str(shape)) if shape == "mesh" || shape == "hull");
        if let (true, Ok(frost_core::Value::Str(file))) = (shaped, world.get(entity, mesh, "file")) {
            if !names.contains(&file) {
                names.push(file);
            }
        }
    }
    for name in listed {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    names
}
