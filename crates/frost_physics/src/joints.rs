//! Joints: the `Joint` components of the world kept as Box2D joints.
//!
//! A joint joins the entity its `from` names (left empty: the entity it is on) to the
//! entity its `to` names (left empty: the world), so an entity can hold one joint itself
//! and any number of entities that are nothing but a joint can name it.
//! It is made when both have bodies, made again when either body is, and removed with
//! its component. Where it holds and what its angles and lengths count from is fixed
//! when it is made; only its motor is changed in place, so a script can drive one
//! without its limits moving.

use std::f32::consts::PI;

use frost_core::{ComponentId, Entity, Rows, World};

use crate::error::Problem;
use crate::ffi::{Body, Joint, Kind, Link, Motion, Space};
use crate::read::{Ids, Role};

/// The five kinds, as `Link::kind` numbers them.
pub(crate) const KINDS: [&str; 5] = ["distance", "revolute", "prismatic", "weld", "wheel"];

/// One entity's joint as it was made.
#[derive(Clone, Debug)]
struct Held {
    entity: Entity,
    joint: Joint,
    link: Link,
    bodies: (Body, Body),
    /// The entities it joins: the one joined to (none: the world), then the one held.
    ends: (Option<Entity>, Entity),
}

/// Every joint, by its entity's slot.
#[derive(Clone, Debug, Default)]
pub(crate) struct Joints {
    held: Vec<Option<Held>>,
    /// A body that never moves, for joints to the world. Made when first needed.
    ground: Option<Body>,
    visit: Vec<Entity>,
    /// The entities whose joint was made between two things that never move, since
    /// the simulation last took them to warn of.
    pub(crate) idle: Vec<Entity>,
}

/// The number fields of a `Joint`, in the order [`Columns`] holds them.
const NUMBERS: [&str; 12] =
    ["x", "y", "to_x", "to_y", "angle", "length", "min", "max", "speed", "power", "spring", "damping"];

/// Every `Joint` field as its column, each found by its name once for a whole sync
/// rather than once for each joint each step.
struct Columns<'w> {
    world: &'w World,
    joint: ComponentId,
    /// `kind`, `from` and `to`.
    texts: [&'w [String]; 3],
    numbers: [Rows<'w, f32>; 12],
    /// `limit` and `collide`.
    flags: [Rows<'w, bool>; 2],
}

impl<'w> Columns<'w> {
    /// The columns, which this crate declared: `None` only for a world it did not.
    fn of(world: &'w World, ids: &Ids) -> Option<Self> {
        let text = |name| world.column_str(ids.joint, name);
        let number = |at: usize| world.column_f32(ids.joint, NUMBERS[at]);
        let flag = |name| world.column_bool(ids.joint, name);
        Some(Self {
            world,
            joint: ids.joint,
            texts: [text("kind")?, text("from")?, text("to")?],
            numbers: [
                number(0)?,
                number(1)?,
                number(2)?,
                number(3)?,
                number(4)?,
                number(5)?,
                number(6)?,
                number(7)?,
                number(8)?,
                number(9)?,
                number(10)?,
                number(11)?,
            ],
            flags: [flag("limit")?, flag("collide")?],
        })
    }

    /// A text field (0 `kind`, 1 `from`, 2 `to`) of an entity, or "" when it has none.
    fn text(&self, entity: Entity, which: usize) -> &'w str {
        self.world.row(entity, self.joint).map_or("", |row| self.texts[which][row].as_str())
    }

    /// A number field by its place in [`NUMBERS`], or 0 when the entity has none.
    fn number(&self, entity: Entity, at: usize) -> f32 {
        self.world.row(entity, self.joint).map_or(0.0, |row| self.numbers[at].at(row))
    }

    /// `limit` (0) or `collide` (1), or false when the entity has none.
    fn flag(&self, entity: Entity, which: usize) -> bool {
        self.world.row(entity, self.joint).is_some_and(|row| self.flags[which].at(row))
    }
}

/// Reads an entity's `Joint` into Box2D's units: metres and radians.
fn link(columns: &Columns, entity: Entity, unit: f32) -> Result<Link, Problem> {
    let found = columns.text(entity, 0);
    if found == "ball" {
        return Err(Problem::Joined(
            "is a \"ball\" joint, which is a 3D game's: a 2D joint turns about one point with \"revolute\""
                .to_owned(),
        ));
    }
    let Some(kind) = KINDS.iter().position(|kind| *kind == found) else {
        return Err(Problem::Joint(found.to_owned()));
    };
    // Each number by its place in NUMBERS: no name is compared for a joint.
    let [x, y, to_x, to_y, angle, length, min, max, speed, power, spring, damping] =
        std::array::from_fn(|at| columns.number(entity, at));
    let degrees = PI / 180.0;
    // A hinge turns and a wheel spins; the others move along a line.
    let turns = kind == 1;
    let (reach, spin) = (if turns { degrees } else { 1.0 / unit }, matches!(kind, 1 | 4));
    let (least, most) = (min * reach, max * reach);
    let (least, most) = (least.min(most), least.max(most));
    // Box2D keeps a hinge's limits inside half a turn each way.
    let edge = if turns { 0.99 * PI } else { f32::MAX };
    let numbers = [
        x / unit,
        y / unit,
        to_x / unit,
        to_y / unit,
        angle * degrees,
        length.max(0.0) / unit,
        least.clamp(-edge, edge),
        most.clamp(-edge, edge),
        speed * if spin { degrees } else { 1.0 / unit },
        // A force in mass times units a second squared, or a torque with one more unit.
        power.max(0.0) / if spin { unit * unit } else { unit },
        spring.max(0.0),
        damping.max(0.0),
    ];
    if numbers.iter().any(|number| !number.is_finite()) {
        return Err(Problem::NotANumber("joint"));
    }
    Ok(Link { kind: kind as u8, numbers, limit: columns.flag(entity, 0), collide: columns.flag(entity, 1) })
}

impl Joints {
    /// Makes every handle kept here `space`'s (see [`Space::own`]), as a snapshot put back
    /// into it needs; whether the ground body, when there is one, is a living body of it.
    /// A joint and what it holds are asked at each use whether they are still there.
    pub(crate) fn own(&mut self, space: &Space) -> bool {
        for held in self.held.iter_mut().flatten() {
            held.joint = space.own_joint(held.joint);
            held.bodies = (space.own(held.bodies.0), space.own(held.bodies.1));
        }
        self.ground = self.ground.map(|ground| space.own(ground));
        self.ground.is_none_or(|ground| space.holds(ground))
    }

    /// How many joints are made.
    pub(crate) fn len(&self) -> usize {
        self.held.iter().flatten().count()
    }

    /// Removes the joints whose entity or component is gone. Call it before bodies are
    /// removed, so that what a joint held is woken.
    pub(crate) fn forget(&mut self, world: &World, ids: &Ids, space: &mut Space) {
        for slot in &mut self.held {
            let gone = slot
                .as_ref()
                .is_some_and(|held| !world.is_alive(held.entity) || !world.has(held.entity, ids.joint));
            if let Some(held) = slot.take_if(|_| gone) {
                space.unjoin(held.joint);
            }
        }
    }

    /// Removes the joints one of whose ends has been despawned, and returns the entities
    /// that had them. Joining to something that then goes away is what a game does when
    /// a rope is cut or a crate breaks: not a mistake to stop the game for.
    pub(crate) fn orphaned(&mut self, world: &World, space: &mut Space) -> Vec<Entity> {
        let mut orphans = Vec::new();
        for slot in &mut self.held {
            let gone = |held: &Held| {
                world.is_alive(held.entity)
                    && (!world.is_alive(held.ends.1) || held.ends.0.is_some_and(|to| !world.is_alive(to)))
            };
            if let Some(held) = slot.take_if(|held| gone(held)) {
                space.unjoin(held.joint);
                orphans.push(held.entity);
            }
        }
        orphans
    }

    /// Makes the joints equal to the components. `body_of` is the body an entity has
    /// now. Returns the first mistake found, with the entity it is about; that entity
    /// is left without a joint.
    pub(crate) fn sync(
        &mut self,
        world: &World,
        ids: &Ids,
        unit: f32,
        space: &mut Space,
        body_of: &dyn Fn(Entity) -> Option<(Body, Role)>,
    ) -> Option<(Entity, Problem)> {
        if world.len(ids.joint) == 0 && self.held.iter().all(Option::is_none) {
            return None;
        }
        let mut visit = std::mem::take(&mut self.visit);
        visit.clear();
        visit.extend(world.entities(ids.joint));
        visit.sort_unstable_by_key(|entity| entity.index());
        let mut first = None;
        let Some(columns) = Columns::of(world, ids) else {
            self.visit = visit;
            return None;
        };
        for &entity in &visit {
            if let Err(problem) = self.sync_one(&columns, unit, space, body_of, entity) {
                if let Some(held) = self.held.get_mut(entity.index() as usize).and_then(Option::take) {
                    space.unjoin(held.joint);
                }
                first.get_or_insert((entity, problem));
            }
        }
        self.visit = visit;
        first
    }

    fn sync_one(
        &mut self,
        columns: &Columns,
        unit: f32,
        space: &mut Space,
        body_of: &dyn Fn(Entity) -> Option<(Body, Role)>,
        entity: Entity,
    ) -> Result<(), Problem> {
        let world = columns.world;
        let link = link(columns, entity, unit)?;
        // An entity another names, as a body a joint can hold.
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
        let (holds, own, role) = match columns.text(entity, 1) {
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
        let (to, other, far) = match columns.text(entity, 2) {
            "" => {
                let ground = self.ground.get_or_insert_with(|| {
                    space.body(Kind::Static, Motion::default(), 0.0, 0.0, false, false)
                });
                (None, *ground, Role::Static)
            }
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
            let live = space.held(held.joint).is_some();
            let mut same = Link { numbers: held.link.numbers, ..link };
            (same.numbers[8], same.numbers[9]) = (link.numbers[8], link.numbers[9]);
            if live && held.entity == entity && held.bodies == (other, own) && same == link {
                if held.link != link {
                    space.drive(held.joint, link.kind, link.numbers[8], link.numbers[9]);
                    held.link = link;
                }
                return Ok(());
            }
            space.unjoin(held.joint);
        }
        let joint = space.join(other, own, &link);
        if role == Role::Static && far == Role::Static {
            self.idle.push(entity);
        }
        self.held[slot] = Some(Held { entity, joint, link, bodies: (other, own), ends: (to, holds) });
        Ok(())
    }

    /// Every joint as it is now: see [`crate::Joint`].
    pub(crate) fn drawn(&self, space: &Space, unit: f32) -> Vec<crate::Joint> {
        let drawn = |held: &Held| {
            let [ax, ay, bx, by] = space.held(held.joint)?;
            Some(crate::Joint {
                entity: held.entity,
                kind: KINDS[usize::from(held.link.kind)],
                a: (ax * unit, ay * unit),
                b: (bx * unit, by * unit),
            })
        };
        self.held.iter().flatten().filter_map(drawn).collect()
    }
}

frost_core::bytes_struct!(Held { entity, joint, link, bodies, ends });
frost_core::bytes_struct!(Joints { held, ground, visit, idle });
