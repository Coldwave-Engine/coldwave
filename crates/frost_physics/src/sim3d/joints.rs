//! Joints in 3D: the `Joint` components of the world kept as Jolt's constraints, as the
//! 2D simulation keeps them as Box2D's (`crate::joints`), with 2D's fields and a third
//! side (`z`, `to_z` and the axis `axis_x`, `axis_y`, `axis_z`).
//!
//! A joint joins the entity its `from` names (left empty: the entity it is on) to the
//! entity its `to` names (left empty: the world). It is made when both have bodies, made
//! again when either body is or a field but its motor's changes (`speed` and `power`, and
//! for a hinge or a slider `spring`, `damping` and `target` too), and removed with its
//! component. What it was made as, in its two bodies' own frames, is kept beside it,
//! so a snapshot makes it again exactly, here or in another space of the same game.
//!
//! The axis of a hinge or a slider is `axis_x..z` made one long; all 0 is 2D's: a hinge
//! turns about z, and a slider slides along `angle` in the x-y plane. Given an axis, a
//! slider's `angle` is not read.

use std::f32::consts::PI;

use frost_core::{ComponentId, Entity, World};

use super::read::Role;
use crate::error::Problem;
use crate::jolt::{Space, WORLD};
use crate::read::{flag, num, text};

/// What a joint is made from, in Jolt's units: see `vj_joint_create` in `jolt.cpp` for the
/// seventeen numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Link {
    /// 0 distance, 1 revolute, 2 prismatic, 3 weld, 4 ball.
    pub(crate) kind: u8,
    pub(crate) numbers: [f32; 17],
    pub(crate) limit: bool,
    pub(crate) collide: bool,
}

/// The five kinds, as `Link::kind` numbers them.
pub(crate) const KINDS: [&str; 5] = ["distance", "revolute", "prismatic", "weld", "ball"];

/// The number fields of a `Joint` read in 3D.
const NUMBERS: [&str; 17] = [
    "x", "y", "z", "to_x", "to_y", "to_z", "axis_x", "axis_y", "axis_z", "angle", "length", "min", "max",
    "speed", "power", "spring", "target",
];

/// How many times a moving body held between two others may be outweighed by the lighter
/// of them before the load warns (`W1118`): Jolt's solver works joint by joint, and a
/// light body between two heavy ones passes on too little of the force between them, so
/// it may shake. Proposed, not a law: Jolt's own notes put a pair within about ten times
/// of each other, and 3 is set between one robot's two failing cases (a 0.05 kg neck
/// between a 0.2 kg mast and a 1.31 kg head, 4 times, shook at 690 degrees a second; a
/// 0.03 kg knuckle, 10.3 times, swung 30 degrees) and its four that hold still (1.1 to
/// 1.75 times).
pub(crate) const BETWEEN: f32 = 3.0;

/// One entity's joint as it was made.
#[derive(Clone, Debug)]
pub(crate) struct Held {
    pub(crate) entity: Entity,
    /// Its number in Jolt's table of joints.
    pub(crate) number: u32,
    pub(crate) link: Link,
    /// The body numbers it joins: `to` (`WORLD` for the world), then `from`.
    pub(crate) bodies: (u32, u32),
    /// The entities it joins: the one joined to (none: the world), then the one held.
    ends: (Option<Entity>, Entity),
    /// What it was made as, in its bodies' own frames: see `Space::frames`.
    pub(crate) frames: Vec<u8>,
    /// For a hinge that turns all the way round (no limits): the whole turns it has made
    /// since it was made, and the angle Jolt gave after the last step (radians, -pi to
    /// pi), counted after every step whether read or not: see [`Joints::count_turns`].
    turns: i32,
    last: f32,
}

impl Held {
    /// Whether it is a hinge that can turn all the way round, whose turns are counted.
    fn round(&self) -> bool {
        let [least, most] = [self.link.numbers[10], self.link.numbers[11]];
        self.link.kind == 1 && !(self.link.limit && (least > -PI || most < PI))
    }
}

/// Every joint, by its entity's slot.
#[derive(Clone, Debug, Default)]
pub(crate) struct Joints {
    pub(crate) held: Vec<Option<Held>>,
    /// Joint numbers given back, to be used again before a new one: the last first.
    free: Vec<u32>,
    /// The next joint number never used.
    next: u32,
    visit: Vec<Entity>,
    /// The entities whose joint was made between two things that never move, since the
    /// simulation last took them to warn of.
    pub(crate) idle: Vec<Entity>,
    /// What else a joint made since then should be warned of: the entity, the code
    /// (`W1118`, `W1119`) and the words after its name.
    pub(crate) noted: Vec<(Entity, String, String)>,
}

/// What is odd about a joint made as `link` that the engine makes anyway, in words: a
/// hinge's or a slider's limits that Jolt holds otherwise than written (`W1119`).
fn odd_limits(link: &Link, unit: f32) -> Option<String> {
    let [least, most] = [link.numbers[10], link.numbers[11]];
    let (degrees, wide) = (180.0 / PI, PI);
    match link.kind {
        1 if link.limit && (least > 0.0 || most < 0.0 || least < -wide || most > wide) => Some(format!(
            "its `Joint` is a hinge whose limits, {:.1} to {:.1} degrees, do not hold how it was made (0) inside -180 to 180: Jolt counts a hinge's turn from how it was made, so it is held between {:.1} and {:.1} instead. Make it turned inside its limits",
            least * degrees,
            most * degrees,
            least.clamp(-wide, 0.0) * degrees,
            most.clamp(0.0, wide) * degrees
        )),
        2 if link.limit && (least > 0.0 || most < 0.0) => Some(format!(
            "its `Joint` is a slider whose limits, {:.3} to {:.3}, do not hold where it was made (0): Jolt counts a slider's travel from where it was made, so it is held between {:.3} and {:.3} instead. Make it inside its limits",
            least * unit,
            most * unit,
            least.min(0.0) * unit,
            most.max(0.0) * unit
        )),
        _ => None,
    }
}

/// What a 3D joint cannot be, in words: each refused when the scene loads.
fn refused(kind: &str, spring: f32, power: f32, limit: bool) -> Option<&'static str> {
    match kind {
        "wheel" => Some("is a \"wheel\", which a 3D game does not have: a car's wheels come with a `Vehicle` on its body. Join a wheel of your own to its axle with \"revolute\""),
        "weld" if spring > 0.0 => Some("is a \"weld\" with a `spring`, and a 3D weld does not give. Leave `spring` at 0, or join the two with \"revolute\" or \"prismatic\" and a spring"),
        "distance" if power > 0.0 => Some("is a \"distance\" joint with `power`, and a 3D distance joint has no motor. Leave `power` at 0, or drive a \"prismatic\" joint"),
        "ball" if limit => Some("is a \"ball\" with `limit`, and a ball's limits (how far it swings and twists) are not in yet: they come as their own part. Leave `limit` false"),
        _ => None,
    }
}

/// Reads an entity's `Joint` into Jolt's units: metres and radians.
fn link(world: &World, joint: ComponentId, entity: Entity, unit: f32) -> Result<Link, Problem> {
    let found = text(world, entity, joint, "kind");
    let [x, y, z, to_x, to_y, to_z, ax, ay, az, angle, length, min, max, speed, power, spring, target] =
        NUMBERS.map(|name| num(world, entity, joint, name));
    let (limit, collide) = (flag(world, entity, joint, "limit"), flag(world, entity, joint, "collide"));
    if let Some(why) = refused(found, spring, power, limit) {
        return Err(Problem::Joined(why.to_owned()));
    }
    let Some(kind) = KINDS.iter().position(|kind| *kind == found) else {
        return Err(Problem::Joint3d(found.to_owned()));
    };
    let damping = num(world, entity, joint, "damping");
    let degrees = std::f32::consts::PI / 180.0;
    // A hinge turns; the others move along a line or hold a length.
    let turns = kind == 1;
    let reach = if turns { degrees } else { 1.0 / unit };
    let (least, most) = (min * reach, max * reach);
    // The axis made one long; none is 2D's: z for a hinge, `angle` for a slider.
    let axis = match ([ax, ay, az], kind) {
        ([0.0, 0.0, 0.0], 2) => {
            let angle = f64::from(angle * degrees);
            [frost_core::math::cos(angle) as f32, frost_core::math::sin(angle) as f32, 0.0]
        }
        ([0.0, 0.0, 0.0], _) => [0.0, 0.0, 1.0],
        (given, _) => {
            let long = given.iter().map(|n| n * n).sum::<f32>().sqrt();
            given.map(|n| n / long)
        }
    };
    let numbers = [
        x / unit,
        y / unit,
        z / unit,
        to_x / unit,
        to_y / unit,
        to_z / unit,
        axis[0],
        axis[1],
        axis[2],
        length.max(0.0) / unit,
        least.min(most),
        least.max(most),
        speed * reach,
        // A force is a mass times units a second squared; a torque is that times units.
        power.max(0.0) / if turns { unit * unit } else { unit },
        spring.max(0.0),
        damping.max(0.0),
        target * reach,
    ];
    if numbers.iter().any(|number| !number.is_finite()) {
        return Err(Problem::NotANumber("joint"));
    }
    Ok(Link { kind: kind as u8, numbers, limit, collide })
}

impl Joints {
    /// How many joints are made.
    pub(crate) fn len(&self) -> usize {
        self.held.iter().flatten().count()
    }

    /// A joint number not in use.
    fn number(&mut self) -> u32 {
        self.free.pop().unwrap_or_else(|| {
            self.next += 1;
            self.next - 1
        })
    }

    /// Takes a joint out of the table and gives its number back; Jolt's is gone already
    /// or is removed here.
    fn drop_slot(&mut self, slot: usize, space: &mut Space) -> Option<Held> {
        let held = self.held.get_mut(slot)?.take()?;
        space.unjoin(held.number);
        self.free.push(held.number);
        Some(held)
    }

    /// Forgets the joints that went with a body (`numbers`), so the next sync makes them
    /// again on the bodies their entities have then.
    pub(crate) fn lost(&mut self, numbers: &[u32], space: &mut Space) {
        for slot in 0..self.held.len() {
            if self.held[slot].as_ref().is_some_and(|held| numbers.contains(&held.number)) {
                self.drop_slot(slot, space);
            }
        }
    }

    /// Removes the joints whose entity or component is gone.
    pub(crate) fn forget(&mut self, world: &World, joint: ComponentId, space: &mut Space) {
        for slot in 0..self.held.len() {
            let gone = self.held[slot]
                .as_ref()
                .is_some_and(|held| !world.is_alive(held.entity) || !world.has(held.entity, joint));
            if gone {
                self.drop_slot(slot, space);
            }
        }
    }

    /// Removes the joints one of whose ends has been despawned, and returns the entities
    /// that had them, as the 2D simulation does.
    pub(crate) fn orphaned(&mut self, world: &World, space: &mut Space) -> Vec<Entity> {
        let mut orphans = Vec::new();
        for slot in 0..self.held.len() {
            let gone = self.held[slot].as_ref().is_some_and(|held| {
                world.is_alive(held.entity)
                    && (!world.is_alive(held.ends.1) || held.ends.0.is_some_and(|to| !world.is_alive(to)))
            });
            if gone {
                orphans.extend(self.drop_slot(slot, space).map(|held| held.entity));
            }
        }
        orphans
    }

    /// Makes the joints equal to the components. `body_of` is the body an entity has now.
    /// Returns the first mistake found, with the entity it is about; that entity is left
    /// without a joint.
    pub(crate) fn sync(
        &mut self,
        world: &World,
        joint: ComponentId,
        unit: f32,
        space: &mut Space,
        body_of: &dyn Fn(Entity) -> Option<(u32, Role)>,
    ) -> Option<(Entity, Problem)> {
        if world.len(joint) == 0 && self.held.iter().all(Option::is_none) {
            return None;
        }
        let mut visit = std::mem::take(&mut self.visit);
        visit.clear();
        visit.extend(world.entities(joint));
        visit.sort_unstable_by_key(|entity| entity.index());
        let (mut first, mut made) = (None, Vec::new());
        for &entity in &visit {
            match self.sync_one(world, joint, unit, space, body_of, entity) {
                Ok(true) => made.extend(self.held[entity.index() as usize].as_ref().map(|held| held.number)),
                Ok(false) => (),
                Err(problem) => {
                    self.drop_slot(entity.index() as usize, space);
                    first.get_or_insert((entity, problem));
                }
            }
        }
        self.visit = visit;
        if !made.is_empty() {
            self.between(world, space, &made);
        }
        first
    }

    fn sync_one(
        &mut self,
        world: &World,
        joint: ComponentId,
        unit: f32,
        space: &mut Space,
        body_of: &dyn Fn(Entity) -> Option<(u32, Role)>,
        entity: Entity,
    ) -> Result<bool, Problem> {
        let link = link(world, joint, entity, unit)?;
        let named = |name: &str| match world.named(name) {
            None => Err(Problem::Joined(format!("names \"{name}\", and no entity has that name"))),
            Some(found) => match body_of(found) {
                Some((_, Role::Mover)) => {
                    Err(Problem::Joined(format!("names \"{name}\", which is a `Mover`")))
                }
                Some((body, role)) => Ok((found, body, role)),
                None => Err(Problem::Joined(format!("names \"{name}\", which has no `Collider`"))),
            },
        };
        let (holds, own, role) = match text(world, entity, joint, "from") {
            "" => match body_of(entity) {
                Some((_, Role::Mover)) => return Err(Problem::Joined("is on a `Mover`".to_owned())),
                Some((body, role)) => (entity, body, role),
                None => {
                    return Err(Problem::Joined(
                        "is on an entity with no `Collider`, and has no `from`".to_owned(),
                    ))
                }
            },
            from => named(from)?,
        };
        let (to, other, far) = match text(world, entity, joint, "to") {
            "" => (None, WORLD, Role::Static),
            to => {
                let (found, body, far) = named(to)?;
                if found == holds {
                    return Err(Problem::Joined(format!("joins \"{to}\" to itself")));
                }
                (Some(found), body, far)
            }
        };
        let slot = entity.index() as usize;
        if self.held.len() <= slot {
            self.held.resize_with(slot + 1, || None);
        }
        if let Some(held) = self.held[slot].as_mut() {
            // The motor changes in place: its speed and strength, and a hinge's or a
            // slider's spring and where it pulls to, which remade would count from
            // elsewhere. Anything else makes it again.
            let mut same = link;
            let motor = if matches!(link.kind, 1 | 2) { 12..17 } else { 12..14 };
            same.numbers[motor.clone()].copy_from_slice(&held.link.numbers[motor]);
            let live = space.joint(held.number).is_some();
            if live && held.entity == entity && held.bodies == (other, own) && same == held.link {
                if held.link != link {
                    space.drive(held.number, &motor_of(&link));
                    held.link = link;
                }
                return Ok(false);
            }
            self.drop_slot(slot, space);
        }
        let number = self.number();
        if !space.join(number, other, own, &link) {
            self.free.push(number);
            return Err(Problem::Joined("could not be made between its two bodies".to_owned()));
        }
        if role == Role::Static && far == Role::Static {
            self.idle.push(entity);
        }
        self.noted.extend(odd_limits(&link, unit).map(|said| (entity, "W1119".to_owned(), said)));
        let frames = space.frames(number);
        let last = space.joint_state(number).map_or(0.0, |state| state[0]);
        self.held[slot] = Some(Held {
            entity,
            number,
            link,
            bodies: (other, own),
            ends: (to, holds),
            frames,
            turns: 0,
            last,
        });
        Ok(true)
    }

    /// Warns (`W1118`) of each moving body a joint made now holds that is held between two
    /// bodies both more than [`BETWEEN`] times as heavy as it: what does not move, and the
    /// world, are endlessly heavy. Looked at only when a joint is made.
    fn between(&mut self, world: &World, space: &Space, made: &[u32]) {
        let weighs = |body: u32| match body {
            WORLD => f32::INFINITY,
            _ => space.mass(body).map_or(f32::INFINITY, |(mass, ..)| mass),
        };
        let named =
            |end: Option<Entity>| end.map_or("the world".to_owned(), |end| crate::read::called(world, end));
        let (mut seen, mut noted) = (Vec::new(), Vec::new());
        for held in made.iter().filter_map(|&number| self.by_number(number)) {
            for (body, end) in [(held.bodies.1, Some(held.ends.1)), (held.bodies.0, held.ends.0)] {
                let own = weighs(body);
                if !own.is_finite() || seen.contains(&body) {
                    continue;
                }
                seen.push(body);
                // The other end of every joint on it, the heaviest first.
                let mut around: Vec<(f32, Option<Entity>)> = (self.held.iter().flatten())
                    .filter_map(|other| match other.bodies {
                        (to, from) if from == body => Some((weighs(to), other.ends.0)),
                        (to, from) if to == body => Some((weighs(from), Some(other.ends.1))),
                        _ => None,
                    })
                    .collect();
                around.sort_by(|a, b| b.0.total_cmp(&a.0));
                let [(heavy, far), (light, near), ..] = around[..] else { continue };
                if light > BETWEEN * own {
                    let times = |mass: f32| match mass.is_finite() {
                        true => format!("mass {mass:.3}, {:.1} times as heavy", mass / own),
                        false => "which does not move".to_owned(),
                    };
                    let said = format!(
                        "weighs {own:.3} and is held between \"{}\" ({}) and \"{}\" ({}): Jolt's solver passes too little force through a light body between heavy ones, so it may shake or go unstable. Keeping it within {BETWEEN} times of the lighter of the two (a denser part) is likely to help, as may more `substeps`",
                        named(far),
                        times(heavy),
                        named(near),
                        times(light)
                    );
                    noted.extend(end.map(|end| (end, "W1118".to_owned(), said)));
                }
            }
        }
        self.noted.append(&mut noted);
    }

    /// Counts the whole turns of every hinge that turns all the way round, after a step:
    /// one whose angle went from near pi to near -pi (a jump of more than half a turn,
    /// which no joint makes in one step) has gone a turn further. A compare and an add
    /// each, and nothing for a game with no such hinge.
    pub(crate) fn count_turns(&mut self, space: &Space) {
        for held in self.held.iter_mut().flatten().filter(|held| held.round()) {
            let Some([now, ..]) = space.joint_state(held.number) else { continue };
            if now - held.last > PI {
                held.turns -= 1;
            } else if now - held.last < -PI {
                held.turns += 1;
            }
            held.last = now;
        }
    }

    /// An entity's joint as the last step left it, in world units and degrees: see
    /// [`frost_core::JointState3d`]. `dt` is the step's length and `substeps` how many
    /// times Jolt solved inside it, the last of which its impulses are of. Reads only.
    pub(crate) fn state(
        &self,
        space: &Space,
        entity: Entity,
        unit: f32,
        (dt, substeps): (f32, u32),
    ) -> Option<frost_core::JointState3d> {
        let held = self.held.get(entity.index() as usize)?.as_ref().filter(|held| held.entity == entity)?;
        let [at, rate, motor, limits, fx, fy, fz] = space.joint_state(held.number)?;
        // An impulse over the time it was given in is a force (or a turning force).
        let per = if dt > 0.0 { substeps as f32 / dt } else { 0.0 };
        let (reach, effort) = match held.link.kind {
            1 => (f64::from(180.0 / PI), unit * unit),
            _ => (f64::from(unit), unit),
        };
        let whole = if held.round() { f64::from(held.turns) * std::f64::consts::TAU } else { 0.0 };
        let limit = if limits > 0.0 {
            -1
        } else if limits < 0.0 {
            1
        } else {
            0
        };
        Some(frost_core::JointState3d {
            kind: KINDS[usize::from(held.link.kind)],
            at: (f64::from(at) + whole) * reach,
            rate: (f64::from(rate) * reach) as f32,
            effort: motor * per * effort,
            limit,
            force: [fx, fy, fz].map(|impulse| impulse * per * unit),
        })
    }

    /// Every joint as it is now, in world units: see [`crate::Joint3d`].
    pub(crate) fn drawn(&self, space: &Space, unit: f32) -> Vec<crate::Joint3d> {
        let drawn = |held: &Held| {
            let [ax, ay, az, bx, by, bz, x, y, z] = space.joint_points(held.number)?;
            Some(crate::Joint3d {
                entity: held.entity,
                kind: KINDS[usize::from(held.link.kind)],
                a: [ax * unit, ay * unit, az * unit],
                b: [bx * unit, by * unit, bz * unit],
                axis: [x, y, z],
            })
        };
        self.held.iter().flatten().filter_map(drawn).collect()
    }

    /// The joint numbers' bodies and frames, for a snapshot to make them again.
    pub(crate) fn by_number(&self, number: u32) -> Option<&Held> {
        self.held.iter().flatten().find(|held| held.number == number)
    }
}

frost_core::bytes_struct!(Held { entity, number, link, bodies, ends, frames, turns, last });
frost_core::bytes_struct!(Joints { held, free, next, visit, idle, noted });

/// The five numbers of a link's motor, as [`Space::drive`] takes them.
pub(crate) fn motor_of(link: &Link) -> [f32; 5] {
    [12, 13, 14, 15, 16].map(|at| link.numbers[at])
}
