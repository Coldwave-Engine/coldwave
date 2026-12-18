//! What a C# script asks of the physics while its step runs: Luau's `physics.ray`,
//! `cast`, `overlap`, `ground`, `mass`, `wheels`, `joint`, `impulse`, `force`, `pause` and
//! `paused`, as calls of `calls.rs` (numbers 35 to 45, and 92). The questions are answered by the
//! physics, which keeps its own memory, so nothing of the world a step holds is read for
//! them; a push and a pause change the world, and are done when the step returns, as
//! every change of a C# call is.
//!
//! Each question says whether it is asked in 2D's form or 3D's (`numbers[0]` is 2 or 3,
//! as the C# overload was), and one asked in the other form than the game's is refused
//! with Luau's sentence.

use frost_core::{Data, Entity, Value, World, PHYSICS_PAUSED};

use super::calls::{numbers_of, real, thing, writable, Answer, Asked, Calls, Change, Target};

/// The shape a 3D cast or overlap moves or places, by the number the C# library writes: 0 a
/// box, 1 a ball, 2 a capsule.
fn probe(call: &str, given: f64) -> Result<frost_core::Probe3d, String> {
    match given {
        0.0 => Ok(frost_core::Probe3d::Box),
        1.0 => Ok(frost_core::Probe3d::Sphere),
        2.0 => Ok(frost_core::Probe3d::Capsule),
        _ => Err(format!("`{call}` was given no shape the engine knows: {given}")),
    }
}

/// Every layer.
const ALL: u32 = 0xffff;

fn spatial(world: &World) -> bool {
    world.component("Transform").and_then(|transform| world.field(transform, "z")).is_some()
}

fn layers(call: &str, given: f64) -> Result<u32, String> {
    if given.fract() == 0.0 && (0.0..=f64::from(ALL)).contains(&given) {
        return Ok(given as u32);
    }
    Err(format!(
        "`{call}` needs its mask to be a whole number from 0 to {ALL}: one bit for each layer to look at, layer 1 being 1, layer 2 being 2, layer 3 being 4. Leave it out to look at every layer"
    ))
}

fn finite(call: &str, numbers: &[f64]) -> Result<(), String> {
    match numbers.iter().all(|number| number.is_finite()) {
        true => Ok(()),
        false => Err(format!("`{call}` needs its numbers to be numbers: one is not finite")),
    }
}

/// The thing a question passes over, or none.
fn ignored(world: &World, numbers: &[f64]) -> Option<Entity> {
    match thing(world, numbers[0], numbers[1]) {
        Some(Target::Real(entity)) => Some(entity),
        _ => None,
    }
}

impl Calls {
    fn asked(&self, call: &str) -> Result<std::rc::Rc<dyn frost_core::Queries>, String> {
        self.queries.clone().ok_or_else(|| {
            format!("`{call}` needs physics, and this game has none: no scene of it gives an entity a physics component and its project file has no `[physics]` table. Add `[physics]` to the project file (an empty table will do)")
        })
    }

    /// Whether a thing is still there for a question's answer: alive, and not asked to go
    /// this step (Luau's would be gone already).
    fn there(&self, world: &World, entity: Entity) -> bool {
        let leaving = self
            .changes
            .iter()
            .any(|(change, _, _)| matches!(change, Change::Despawn(Target::Real(gone)) if *gone == entity));
        world.is_alive(entity) && !leaving
    }

    /// A question in the other form than the game's.
    fn form(&self, world: &World, call: &str, numbers: &[f64], three: &str) -> Result<bool, String> {
        let asked = numbers[0] == 3.0;
        match (spatial(world), asked) {
            (true, false) => {
                Err(format!("`{call}` in a 3D game takes `{call}({three})`: 2D's form was given"))
            }
            (false, true) => {
                Err(format!("`{call}` in a 2D game takes x and y, and no z: 3D's form was given"))
            }
            (spatial, _) => Ok(spatial),
        }
    }

    fn hit(
        &self,
        world: &World,
        numbers: &mut [f64],
        hit: Option<(Entity, [f32; 3], [f32; 3], f32)>,
    ) -> Asked {
        numbers[..10].fill(0.0);
        if let Some((entity, at, normal, fraction)) = hit.filter(|hit| self.there(world, hit.0)) {
            numbers[0] = 1.0;
            numbers[1..3].copy_from_slice(&numbers_of(Some(Target::Real(entity))));
            for (into, value) in numbers[3..9].iter_mut().zip(at.iter().chain(&normal)) {
                *into = f64::from(*value);
            }
            numbers[9] = f64::from(fraction);
        }
        Ok(Answer::Numbers)
    }

    /// Answers calls 35 to 45.
    pub(crate) fn physics(&mut self, world: &World, op: i32, numbers: &mut [f64], line: u32) -> Asked {
        let f = |at: usize| numbers[at] as f32;
        match op {
            35 => {
                let call = "Physics.Ray";
                let three = self.form(world, call, numbers, "x1, y1, z1, x2, y2, z2, mask?, ignore?")?;
                finite(call, &numbers[1..7])?;
                let (mask, ignore) = (layers(call, numbers[7])?, ignored(world, &numbers[8..10]));
                let queries = self.asked(call)?;
                let hit = match three {
                    true => queries
                        .ray3d([f(1), f(2), f(3)], [f(4), f(5), f(6)], mask, ignore)
                        .map(|hit| (hit.entity, hit.at, hit.normal, hit.fraction)),
                    false => queries
                        .ray((f(1), f(2)), (f(3), f(4)), mask, ignore)
                        .map(|hit| (hit.entity, [hit.x, hit.y, 0.0], [hit.nx, hit.ny, 0.0], hit.fraction)),
                };
                self.hit(world, numbers, hit)
            }
            36 => {
                let call = "Physics.Cast";
                let three =
                    self.form(world, call, numbers, "x, y, z, w, h, d, dx, dy, dz, mask?, ignore?")?;
                finite(call, &numbers[1..10])?;
                let (mask, ignore) = (layers(call, numbers[10])?, ignored(world, &numbers[11..13]));
                let queries = self.asked(call)?;
                let hit = match three {
                    true => queries
                        .cast3d(
                            probe(call, numbers[13])?,
                            [f(1), f(2), f(3)],
                            [f(4), f(5), f(6)],
                            [f(7), f(8), f(9)],
                            mask,
                            ignore,
                        )
                        .map(|hit| (hit.entity, hit.at, hit.normal, hit.fraction)),
                    false => queries
                        .cast((f(1), f(2)), (f(3), f(4)), (f(5), f(6)), mask, ignore)
                        .map(|hit| (hit.entity, [hit.x, hit.y, 0.0], [hit.nx, hit.ny, 0.0], hit.fraction)),
                };
                self.hit(world, numbers, hit)
            }
            37 => {
                let call = "Physics.Overlap";
                let three = self.form(world, call, numbers, "x, y, z, w, h, d, mask?, ignore?")?;
                finite(call, &numbers[1..7])?;
                let (mask, ignore) = (layers(call, numbers[7])?, ignored(world, &numbers[8..10]));
                let queries = self.asked(call)?;
                let found = match three {
                    true => queries.overlap3d(
                        probe(call, numbers[10])?,
                        [f(1), f(2), f(3)],
                        [f(4), f(5), f(6)],
                        mask,
                        ignore,
                    ),
                    false => queries.overlap((f(1), f(2)), (f(3), f(4)), mask, ignore),
                };
                self.listed = found.into_iter().filter(|entity| self.there(world, *entity)).collect();
                numbers[0] = self.listed.len() as f64;
                Ok(Answer::Numbers)
            }
            38 => {
                let found = self.listed.get(numbers[0] as usize).filter(|_| numbers[0] >= 0.0);
                numbers[..2].copy_from_slice(&numbers_of(found.map(|entity| Target::Real(*entity))));
                Ok(Answer::Numbers)
            }
            39 => {
                let mover = real(world, numbers, "Physics.Ground")?;
                let ground =
                    self.asked("Physics.Ground")?.ground(mover).filter(|ground| self.there(world, *ground));
                numbers[..2].copy_from_slice(&numbers_of(ground.map(Target::Real)));
                Ok(Answer::Numbers)
            }
            40 => {
                let entity = real(world, numbers, "Physics.Mass")?;
                let queries = self.asked("Physics.Mass")?;
                let mass = match spatial(world) {
                    true => queries.mass3d(entity).map(|mass| mass.mass),
                    false => queries.mass(entity).map(|mass| mass.mass),
                };
                (numbers[0], numbers[1]) =
                    (f64::from(u8::from(mass.is_some())), f64::from(mass.unwrap_or(0.0)));
                Ok(Answer::Numbers)
            }
            41 => {
                let call = "Physics.Wheels";
                let car = real(world, numbers, call)?;
                if !spatial(world) {
                    return Err(format!("`{call}` is a 3D game's, where a `Vehicle` keeps its wheels: in a 2D game each wheel is a thing of its own, held by a `Joint` of kind \"wheel\", so read its `Transform`"));
                }
                let at = numbers[2] as usize;
                let wheel = self.asked(call)?.wheels3d(car).and_then(|wheels| wheels.get(at).copied());
                numbers[..9].fill(0.0);
                if let Some(wheel) = wheel {
                    numbers[0] = 1.0;
                    for (into, value) in numbers[1..8].iter_mut().zip(wheel.at.iter().chain(&wheel.turn)) {
                        *into = f64::from(*value);
                    }
                    numbers[8] = f64::from(u8::from(wheel.touching));
                }
                Ok(Answer::Numbers)
            }
            #[cfg(feature = "physics3d")]
            92 => {
                let call = "Physics.Joint";
                let held = real(world, numbers, call)?;
                if !spatial(world) {
                    return Err(format!("`{call}` is a 3D game's: a 2D game's joints are read from their bodies' `Transform`s"));
                }
                let found = self.asked(call)?.joint3d(held);
                numbers[..8].fill(0.0);
                if let Some(state) = found {
                    numbers[0] = 1.0;
                    numbers[1] = state.at;
                    numbers[2] = f64::from(state.rate);
                    numbers[3] = f64::from(state.effort);
                    numbers[4] = f64::from(state.limit);
                    for (into, value) in numbers[5..8].iter_mut().zip(state.force) {
                        *into = f64::from(value);
                    }
                }
                Ok(Answer::Numbers)
            }
            42 | 43 => self.push(world, op == 43, numbers, line),
            44 => {
                self.change(Change::Pause(numbers[0] != 0.0), line);
                Ok(Answer::Numbers)
            }
            45 => {
                let asked = self.changes.iter().rev().find_map(|(change, _, _)| match change {
                    Change::Pause(on) => Some(*on),
                    _ => None,
                });
                let paused = asked.unwrap_or_else(|| world.state(PHYSICS_PAUSED) == Some(&Data::Bool(true)));
                numbers[0] = f64::from(u8::from(paused));
                Ok(Answer::Numbers)
            }
            _ => Err(format!("the engine has no call number {op}")),
        }
    }

    /// `Physics.Impulse` and `Physics.Force`, as Luau's `push` and `push3d` work them out:
    /// a change to the body's velocity, and to its turning when made off the middle.
    fn push(&mut self, world: &World, force: bool, numbers: &mut [f64], line: u32) -> Asked {
        let call = if force { "Physics.Force" } else { "Physics.Impulse" };
        let three = self.form(world, call, numbers, "thing, x, y, z, px?, py?, pz?")?;
        let target = writable(world, &numbers[1..3], call)?;
        let Target::Real(entity) = target else {
            numbers[0] = 0.0;
            return Ok(Answer::Numbers);
        };
        let times = if force { self.seconds } else { 1.0 };
        let body = world.component("Body").filter(|body| world.has(entity, *body));
        let queries = self.asked(call)?;
        let mut adds: Vec<(&'static str, f32)> = Vec::new();
        let pushed = if three {
            finite(call, &numbers[3..10])?;
            let push = [3, 4, 5].map(|at| (numbers[at] * f64::from(times)) as f32);
            let at = (numbers[6] != 0.0).then(|| [numbers[7] as f32, numbers[8] as f32, numbers[9] as f32]);
            queries.mass3d(entity).map(|mass| {
                for (field, part) in ["vx", "vy", "vz"].into_iter().zip(push) {
                    adds.push((field, part / mass.mass));
                }
                if let Some(at) = at {
                    let arm = [at[0] - mass.at[0], at[1] - mass.at[1], at[2] - mass.at[2]];
                    let turn = [
                        arm[1] * push[2] - arm[2] * push[1],
                        arm[2] * push[0] - arm[0] * push[2],
                        arm[0] * push[1] - arm[1] * push[0],
                    ];
                    let row = |at: usize| {
                        mass.turning[at * 3] * turn[0]
                            + mass.turning[at * 3 + 1] * turn[1]
                            + mass.turning[at * 3 + 2] * turn[2]
                    };
                    for (at, field) in ["spin_x", "spin_y", "spin_z"].into_iter().enumerate() {
                        adds.push((field, row(at).to_degrees()));
                    }
                }
            })
        } else {
            finite(call, &numbers[3..8])?;
            let push = (numbers[3] as f32 * times, numbers[4] as f32 * times);
            let at = (numbers[5] != 0.0).then(|| (numbers[6] as f32, numbers[7] as f32));
            queries.mass(entity).map(|mass| {
                adds.push(("vx", push.0 / mass.mass));
                adds.push(("vy", push.1 / mass.mass));
                if let (Some(at), true) = (at, mass.turning > 0.0) {
                    let turn = (at.0 - mass.x) * push.1 - (at.1 - mass.y) * push.0;
                    adds.push(("spin", (turn / mass.turning).to_degrees()));
                }
            })
        };
        let Some(body) = body.filter(|_| pushed.is_some()) else {
            numbers[0] = 0.0;
            return Ok(Answer::Numbers);
        };
        for (field, by) in adds {
            if matches!(world.get(entity, body, field), Ok(Value::F32(_))) {
                self.change(Change::Add { thing: target, component: body, field, by }, line);
            }
        }
        numbers[0] = 1.0;
        Ok(Answer::Numbers)
    }
}
