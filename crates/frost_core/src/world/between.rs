//! A picture between two steps. The game steps 60 times a second whatever the display
//! shows: a display at 120 shows each step twice, and one whose frames come a little late
//! shows one, two or three steps a frame. A picture of the world as it last stepped moves
//! by uneven jumps, which is seen as judder. So a live picture is drawn of the world a
//! part of a step behind it: each number that moves smoothly (where a thing is, how it is
//! turned and scaled, the lens, a pose's and a burst of specks' time, a joint a `Bone`
//! turns, where a `Hand` or a `Foot` is put, a `Layer`'s weight, where a `Gaze` points and
//! its lids, a lamp) between the value it had the step before ([`Moment`]) and the one it
//! has now.
//!
//! Only the picture is: [`World::drawn_between`] writes the numbers in between, lends
//! the world to the drawing, and puts every one back as it was, to the bit. Each write
//! and each putting back is a write as the renderer reads writes ([`World::written_since`],
//! the versions), so what it keeps of a row it draws again; no tracker hears of them and
//! no change tick moves, and the checksum, which reads the values, never sees one. A
//! system of the game that keeps marks (the physics) sees rows written that hold what it
//! last wrote, and leaves them as they are.
//!
//! What did not move smoothly is drawn as it is: a thing that was not there the step
//! before, a clock that went back (a clip started again) or far ahead, a thing that jumped
//! (more than [`JUMP_3D`] metres or [`JUMP_2D`] units, or turned more than a quarter turn,
//! in one step), a lamp lit or put out, and numbers that are about something else than they
//! were ([`Moves::about`]: another clip, another joint, under another thing): a camera cut
//! or a thing put somewhere else is not swept across the screen.
//!
//! And while the game holds a pointer ([`World::capture`]), a camera is a look the mouse
//! turns: drawn turned between two steps it would show the mouse's motion up to a step
//! late (measured on `fixtures/orbit`: 0.625 of a step on average, a whole one at worst, at 60 and at
//! 120 pictures a second). So then each camera, and each thing it is under, is drawn
//! turned as its newest step left it, and only its place is drawn between. A recorded
//! run's pictures are the steps themselves, so none of them changes.

use std::sync::Arc;

use super::store::Store;
use super::{next_version, ComponentId, World, NO_ROW};
use crate::column::Column;
use crate::quat;
use crate::rows::{Rows, RowsMut};
use crate::schema::FieldType;

/// How a field is drawn between two of its values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Way {
    /// Along a line: a scale, a lens.
    #[default]
    Line,
    /// Along a line, and where the thing is: a step farther than a jump is not drawn
    /// between.
    Place,
    /// An angle in degrees, the short way round.
    Angle,
    /// A clock, which only goes forward: one that went back, or on by more than
    /// [`JUMP_CLOCK`], was set, and is drawn as it is.
    Clock,
    /// A lamp's, along a line: one lit or put out is so at once.
    Lamp,
    /// How far a pose's fade has gone. One that went back began in this step, from nothing.
    Fade,
    /// The clock of the clip under a fade: as the fade begins, the pose's own `Then`.
    Under,
    /// Where a pose's clock was, drawn as it is.
    Then,
    /// One part of a quaternion: the four together, the short way, by `quat::slerp`. Four
    /// zeros are no turn (a `Hand` left as its pose has it), and none is drawn between.
    Turn,
}

/// The numbers of one component that move smoothly.
struct Moves {
    component: &'static str,
    /// What says what they are numbers of, by component and field: where one of these
    /// changed, or came or went, they are of something else and drawn as they are.
    about: &'static [(&'static str, &'static str)],
    fields: &'static [(&'static str, Way)],
}

/// Where a thing is and how it is turned, then the fields given.
macro_rules! placed {
    ($($more:expr),*) => {
        &[
            ("x", Way::Place),
            ("y", Way::Place),
            ("z", Way::Place),
            ("qx", Way::Turn),
            ("qy", Way::Turn),
            ("qz", Way::Turn),
            ("qw", Way::Turn),
            $($more),*
        ]
    };
}

/// The numbers that move smoothly, by component.
const MOVING: [Moves; 13] = [
    Moves {
        component: "Transform",
        about: &[(crate::PARENT, "of"), (crate::PARENT, "joint")],
        fields: placed![("sx", Way::Line), ("sy", Way::Line), ("sz", Way::Line)],
    },
    Moves { component: "Rotation", about: &[], fields: &[("angle", Way::Angle)] },
    Moves { component: "Scale", about: &[], fields: &[("x", Way::Line), ("y", Way::Line)] },
    Moves {
        component: "Camera",
        about: &[],
        fields: &[("zoom", Way::Line), ("fov", Way::Line), ("focus", Way::Line), ("blur", Way::Line)],
    },
    Moves { component: "Shake", about: &[], fields: &[("x", Way::Line), ("y", Way::Line)] },
    Moves {
        component: crate::POSE,
        about: &[(crate::POSE, "clip")],
        fields: &[
            ("time", Way::Clock),
            ("from_time", Way::Under),
            ("blend", Way::Fade),
            ("then", Way::Then),
            ("x", Way::Line),
            ("y", Way::Line),
        ],
    },
    Moves { component: crate::BURST, about: &[], fields: &[("time", Way::Clock)] },
    // A joint's place is in its model's own measure, so no distance is a jump of it.
    Moves {
        component: "Bone",
        about: &[("Bone", "of"), ("Bone", "joint"), ("Bone", "translation")],
        fields: &[
            ("qx", Way::Turn),
            ("qy", Way::Turn),
            ("qz", Way::Turn),
            ("qw", Way::Turn),
            ("x", Way::Line),
            ("y", Way::Line),
            ("z", Way::Line),
        ],
    },
    Moves {
        component: crate::HAND,
        about: &[
            (crate::HAND, "of"),
            (crate::HAND, "joint"),
            (crate::HAND, "mark"),
            (crate::HAND, "to"),
            (crate::HAND, "on"),
        ],
        fields: placed![
            ("held", Way::Line),
            ("weight", Way::Line),
            ("elbow", Way::Line),
            ("stretch", Way::Line)
        ],
    },
    // Not `seen` yet, it was nowhere.
    Moves {
        component: crate::FOOT,
        about: &[(crate::FOOT, "of"), (crate::FOOT, "joint"), (crate::FOOT, "seen")],
        fields: &[
            ("x", Way::Place),
            ("y", Way::Place),
            ("z", Way::Place),
            ("nx", Way::Line),
            ("ny", Way::Line),
            ("nz", Way::Line),
            ("weight", Way::Line),
        ],
    },
    Moves {
        component: crate::LAYER,
        about: &[(crate::LAYER, "of"), (crate::LAYER, "from"), (crate::LAYER, "additive")],
        fields: &[("weight", Way::Line)],
    },
    // A blink that is over goes back to wait for the next, as a clip started again.
    Moves {
        component: crate::GAZE,
        about: &[(crate::GAZE, "of"), (crate::GAZE, "seen")],
        fields: &[
            ("yaw", Way::Line),
            ("pitch", Way::Line),
            ("head_yaw", Way::Line),
            ("head_pitch", Way::Line),
            ("weight", Way::Line),
            ("blinked", Way::Clock),
        ],
    },
    Moves {
        component: "Light",
        about: &[("Light", "kind")],
        fields: &[
            ("energy", Way::Lamp),
            ("range", Way::Lamp),
            ("inner", Way::Line),
            ("outer", Way::Line),
            ("fog", Way::Line),
        ],
    },
];

/// Farther than this in one step, in metres, a 3D thing jumped (480 metres a second).
pub const JUMP_3D: f32 = 8.0;
/// The same for a 2D thing, in its units, which are a picture's pixels (7680 a second).
pub const JUMP_2D: f32 = 128.0;
/// Turned more than this in one step, in degrees, a thing jumped.
const JUMP_TURN: f64 = 90.0;
/// Farther ahead than this in one step, in seconds, a clock was set (sixty times as fast as
/// a clip plays).
const JUMP_CLOCK: f32 = 1.0;

/// The numbers that move smoothly, as they were at one step ([`World::moment`]).
#[derive(Clone, Debug, Default)]
pub struct Moment {
    /// The world it was taken of ([`World::lineage`]).
    lineage: u64,
    /// The generation of each slot.
    generations: Vec<u32>,
    parts: Vec<Part>,
    /// What a drawing wrote, and each number it wrote over: kept, so that drawing
    /// between allocates nothing once it has drawn.
    written: Vec<Drawn>,
    back: Vec<Back>,
    /// The slots drawn turned as they are: a camera and what it is under, while the game
    /// holds a pointer.
    steady: Vec<u32>,
}

/// A number written for a drawing: its column, its row, what was drawn and what it held.
type Drawn = (usize, usize, f32, f32);
/// A number to put back: its component, column and row, and what it held.
type Back = (ComponentId, usize, usize, f32);

/// One component's numbers.
#[derive(Clone, Debug, Default)]
struct Part {
    component: Option<ComponentId>,
    /// The row of each slot, or `NO_ROW`.
    row_of: Vec<u32>,
    /// Each field's column, how it moves, and its values by row; a field the component
    /// has not (a 2D `Transform` has no `z`) is left out.
    fields: Vec<(usize, Way, Vec<f32>)>,
    /// What its numbers were about.
    about: Vec<About>,
}

/// A column that says what numbers are about, as it was: read again only once written.
#[derive(Clone, Debug, Default)]
struct About {
    at: Option<(ComponentId, usize)>,
    /// The column's version, and that of the set of its rows.
    version: u64,
    row_of: Vec<u32>,
    /// Its values by row: text in the world's own memory, else true or false.
    texts: Arc<Vec<String>>,
    flags: Vec<u8>,
}

impl About {
    fn version(store: &Store, column: usize) -> u64 {
        store.versions[column].max(store.shape)
    }

    /// Keeps what `field` of `component` says now.
    fn keep(&mut self, world: &World, (component, field): (&str, &str)) {
        let at = world.moving(component).and_then(|component| {
            Some((component, world.stores[component.0 as usize].schema.field_index(field)?))
        });
        let Some((component, column)) = at else {
            self.at = None;
            return;
        };
        let store = &world.stores[component.0 as usize];
        let now = Self::version(store, column);
        if self.at == at && self.version == now {
            return;
        }
        (self.at, self.version) = (at, now);
        self.row_of.clone_from(&store.row_of);
        self.flags.clear();
        self.texts = match &store.columns[column] {
            Column::Str(texts) => texts.clone(),
            Column::Numbers { .. } => {
                let flags = store.numbers(&world.arena, column, FieldType::Bool);
                self.flags.extend_from_slice(flags.unwrap_or_default());
                Arc::default()
            }
        };
    }

    /// Whether it says something else of the thing in `slot` now than it did.
    fn changed(&self, world: &World, slot: usize) -> bool {
        let Some((component, column)) = self.at else { return false };
        let Some(store) = world.stores.get(component.0 as usize) else { return false };
        if self.version == Self::version(store, column) {
            return false;
        }
        let was = self.row_of.get(slot).filter(|row| **row != NO_ROW).map(|row| *row as usize);
        match (was, store.row(slot as u32)) {
            (None, None) => false,
            (Some(was), Some(now)) => match &store.columns[column] {
                Column::Str(texts) => self.texts.get(was) != texts.get(now),
                Column::Numbers { .. } => {
                    let flags = store.numbers(&world.arena, column, FieldType::Bool);
                    self.flags.get(was) != flags.and_then(|flags| flags.get(now))
                }
            },
            _ => true,
        }
    }
}

impl World {
    /// The component `name` whose numbers the drawing reads: what bends a body is a 3D
    /// game's, and in a 2D one a part of that name is the game's own.
    fn moving(&self, name: &str) -> Option<ComponentId> {
        match ["Bone", crate::HAND, crate::FOOT, crate::LAYER, crate::GAZE].contains(&name) {
            true => crate::spatial(self, name),
            false => self.component(name),
        }
    }

    /// Keeps the numbers that move smoothly as they are now, in `into` (whose room is
    /// used again): what [`World::drawn_between`] draws from. Reads, and writes nothing.
    pub fn moment(&self, into: &mut Moment) {
        into.lineage = self.lineage.0;
        into.generations.clone_from(&self.generations);
        into.parts.resize_with(MOVING.len(), Part::default);
        for (Moves { component, about, fields }, part) in MOVING.iter().zip(&mut into.parts) {
            part.component = self.moving(component).filter(|c| !self.is_empty(*c));
            let Some(component) = part.component else { continue };
            part.about.resize_with(about.len(), About::default);
            for (said, of) in part.about.iter_mut().zip(*about) {
                said.keep(self, *of);
            }
            let store = &self.stores[component.0 as usize];
            part.row_of.clone_from(&store.row_of);
            part.fields.resize_with(fields.len(), Default::default);
            let mut kept = 0;
            for (field, way) in fields.iter() {
                let Some(column) = store.schema.field_index(field) else { continue };
                let Some(values) = store.numbers(&self.arena, column, FieldType::F32) else { continue };
                let (at, how, was) = &mut part.fields[kept];
                (*at, *how) = (column, *way);
                was.clear();
                was.extend(Rows::<f32>::new(values));
                kept += 1;
            }
            part.fields.truncate(kept);
        }
    }

    /// Lends the world to `draw` with each number that moves smoothly `t` of the way
    /// (0 to 1) from what it was in `before`, the step before, to what it is now; then
    /// puts every number back as it was. With `t` 1, or a moment of another world (one
    /// put back, or loaded again), the world is lent as it is.
    pub fn drawn_between<R>(&mut self, before: &mut Moment, t: f32, draw: impl FnOnce(&mut World) -> R) -> R {
        if t.is_nan() || t >= 1.0 || before.lineage != self.lineage.0 {
            return draw(self);
        }
        let t = t.max(0.0);
        let Moment { parts, generations, written, back, steady, .. } = before;
        back.clear();
        self.steady(steady);
        for part in parts.iter() {
            let Some(component) = part.component else { continue };
            if self.stores.get(component.0 as usize).is_none() {
                continue;
            }
            self.between(component, part, generations, t, steady, (written, back));
        }
        let drawn = draw(self);
        // Each number back as it was, written again so that what the drawing kept of its
        // row is drawn again from it.
        let version = next_version();
        for &(component, column, row, value) in back.iter() {
            let store = &mut self.stores[component.0 as usize];
            if let Some(values) = store.numbers_mut(&mut self.arena, column, FieldType::F32) {
                RowsMut::<f32>::new(values).set(row, value);
            }
            store.versions[column] = version;
            store.stamps[row] = version;
            store.writes.push(version, store.rows[row]);
        }
        drawn
    }

    /// Writes one value for a drawing, or puts it back, as [`World::drawn_between`] writes
    /// its numbers: read again by what draws, seen by nothing else. What it held.
    pub(crate) fn lend(
        &mut self,
        entity: crate::Entity,
        component: ComponentId,
        field: &str,
        value: &crate::Value,
    ) -> Option<crate::Value> {
        let row = self.row(entity, component)?;
        let version = next_version();
        let store = &mut self.stores[component.0 as usize];
        let column = store.schema.field_index(field)?;
        let held = store.get(&self.arena, column, row);
        store.set(&mut self.arena, column, row, value);
        store.versions[column] = version;
        store.stamps[row] = version;
        store.writes.push(version, store.rows[row]);
        Some(held)
    }

    /// The slots whose turn is drawn as it is (`into`, whose room is used again): every thing
    /// with a `Camera` and every thing it is under, at most 32 deep as `Parent` allows, while
    /// the game holds the pointer of the player the camera is `For`, or any player's when it
    /// is for more than one.
    fn steady(&self, into: &mut Vec<u32>) {
        into.clear();
        let Some(camera) = self.component("Camera").filter(|_| self.captures != 0) else { return };
        let eyes = self.eyes(crate::PlayerId(0));
        for eye in self.entities(camera).filter(|eye| eyes.owner(*eye).is_none_or(|of| self.captures(of))) {
            let mut at = Some(eye);
            for _ in 0..=32 {
                let Some(thing) = at else { break };
                into.push(thing.index());
                at = self.parent(thing);
            }
        }
    }

    /// [`World::drawn_between`] for one component: each row that was there the step before
    /// and did not jump, written between (but the turn of a slot in `steady`); what it held
    /// kept in `back`.
    fn between(
        &mut self,
        component: ComponentId,
        part: &Part,
        generations: &[u32],
        t: f32,
        steady: &[u32],
        (written, back): (&mut Vec<Drawn>, &mut Vec<Back>),
    ) {
        let store = &self.stores[component.0 as usize];
        let fields = &part.fields;
        let arena = &self.arena;
        let column = |at: usize| {
            store.numbers(arena, fields[at].0, FieldType::F32).map(Rows::<f32>::new).unwrap_or_default()
        };
        // A 3D place has three numbers.
        let jump = if fields.iter().filter(|(_, way, _)| *way == Way::Place).count() == 3 {
            JUMP_3D
        } else {
            JUMP_2D
        };
        let of = |way: Way| fields.iter().position(|(_, is, _)| *is == way);
        let (fade, then) = (of(Way::Fade), of(Way::Then));
        written.clear();
        for row in 0..store.rows.len() {
            let slot = store.rows[row] as usize;
            let was = match part.row_of.get(slot) {
                Some(&was) if was != NO_ROW && generations.get(slot) == Some(&self.generations[slot]) => {
                    was as usize
                }
                _ => continue,
            };
            let old = |at: usize| fields[at].2.get(was).copied();
            let now = |at: usize| column(at).at(row);
            // What did not move is drawn as it is: most of a world, most of the time.
            if (0..fields.len()).all(|at| old(at).is_none_or(|old| old.to_bits() == now(at).to_bits())) {
                continue;
            }
            // A place that went farther than a jump in one step, or a turn more than a
            // quarter turn: the thing is drawn where it is.
            let mut moved = 0.0f32;
            let (mut turn_was, mut turn_now) = ([0.0f64; 4], [0.0f64; 4]);
            let mut turns = 0;
            for (at, (_, way, _)) in fields.iter().enumerate() {
                let Some(old) = old(at) else { continue };
                if *way == Way::Place {
                    moved += (now(at) - old) * (now(at) - old);
                }
                if *way == Way::Turn && turns < 4 {
                    (turn_was[turns], turn_now[turns]) = (f64::from(old), f64::from(now(at)));
                    turns += 1;
                }
            }
            let turns = turns == 4 && turn_was != [0.0; 4] && turn_now != [0.0; 4];
            let turned = turns && turn_angle(turn_was, turn_now) > JUMP_TURN;
            if moved.sqrt() > jump || turned {
                continue;
            }
            let still = steady.contains(&(slot as u32));
            let blended = (turns && turn_was != turn_now && !still)
                .then(|| quat::slerp(turn_was, turn_now, f64::from(t)));
            // Of something else now: drawn as they are, but a fade that begins with it.
            let anew = part.about.iter().any(|said| said.changed(self, slot));
            let began =
                fade.is_some_and(|at| old(at).is_some_and(|old| now(at) < old || (anew && now(at) < 1.0)));
            let mut turn_at = 0;
            for (at, (_, way, _)) in fields.iter().enumerate() {
                let was = match way {
                    Way::Fade if began => Some(0.0),
                    Way::Under if began => then.and_then(old),
                    _ if anew => None,
                    _ => old(at),
                };
                let (Some(old), now) = (was, now(at)) else { continue };
                let drawn = match way {
                    Way::Line | Way::Place => old + (now - old) * t,
                    Way::Lamp if old != 0.0 && now != 0.0 => old + (now - old) * t,
                    // A fade that is done is of no clip any more: there is none to draw it from.
                    Way::Fade if now >= 1.0 => now,
                    Way::Clock | Way::Under if now - old > JUMP_CLOCK => now,
                    Way::Clock | Way::Fade | Way::Under if now >= old => old + (now - old) * t,
                    Way::Clock | Way::Fade | Way::Under | Way::Then | Way::Lamp => now,
                    Way::Angle if still => now,
                    Way::Angle => {
                        let turn = (now - old + 180.0).rem_euclid(360.0) - 180.0;
                        if f64::from(turn.abs()) > JUMP_TURN {
                            now
                        } else {
                            now - turn * (1.0 - t)
                        }
                    }
                    Way::Turn => {
                        let drawn = blended.map_or(now, |q| q[turn_at] as f32);
                        turn_at += 1;
                        drawn
                    }
                };
                if drawn.to_bits() != now.to_bits() && drawn.is_finite() {
                    written.push((fields[at].0, row, drawn, now));
                }
            }
        }
        let version = next_version();
        let store = &mut self.stores[component.0 as usize];
        for &(column, row, drawn, now) in written.iter() {
            if let Some(values) = store.numbers_mut(&mut self.arena, column, FieldType::F32) {
                RowsMut::<f32>::new(values).set(row, drawn);
            }
            store.versions[column] = version;
            store.stamps[row] = version;
            store.writes.push(version, store.rows[row]);
            back.push((component, column, row, now));
        }
    }
}

/// The angle between two turns, in degrees, the short way.
fn turn_angle(a: quat::Quat, b: quat::Quat) -> f64 {
    let (a, b) = (quat::unit(a), quat::unit(b));
    let cos = a.iter().zip(&b).map(|(a, b)| a * b).sum::<f64>().abs().min(1.0);
    2.0 * libm::acos(cos).to_degrees()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Schema, Value};

    fn world() -> (World, ComponentId, ComponentId) {
        let mut world = World::new();
        let transform = world.declare(crate::Space::Three.transform()).unwrap();
        let pose = world.declare(crate::pose_schema()).unwrap();
        (world, transform, pose)
    }

    fn set(world: &mut World, entity: crate::Entity, c: ComponentId, field: &str, n: f32) {
        world.set(entity, c, field, Value::F32(n)).unwrap();
    }

    fn get(world: &World, entity: crate::Entity, c: ComponentId, field: &str) -> f32 {
        match world.get(entity, c, field).unwrap() {
            Value::F32(n) => n,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_picture_between_two_steps_draws_each_number_between_and_puts_every_bit_back() {
        let (mut world, transform, pose) = world();
        let thing = world.spawn();
        world.insert(thing, transform).unwrap();
        world.insert(thing, pose).unwrap();
        set(&mut world, thing, transform, "x", 1.0);
        set(&mut world, thing, pose, "time", 2.0);
        let mut before = Moment::default();
        world.moment(&mut before);
        // The step: it goes 2 along x, a quarter of a right angle about y, and its clip on.
        set(&mut world, thing, transform, "x", 3.0);
        let q = quat::turn(0.0, 22.5, 0.0);
        for (field, n) in ["qx", "qy", "qz", "qw"].iter().zip(q) {
            set(&mut world, thing, transform, field, n as f32);
        }
        set(&mut world, thing, pose, "time", 2.5);
        let (sum, mark) = (world.checksum(), world.mark());
        let drawn = world.drawn_between(&mut before, 0.25, |world| {
            let turn = ["qx", "qy", "qz", "qw"].map(|field| f64::from(get(world, thing, transform, field)));
            (get(world, thing, transform, "x"), get(world, thing, pose, "time"), turn)
        });
        assert_eq!((drawn.0, drawn.1), (1.5, 2.125));
        assert!((turn_angle([0.0, 0.0, 0.0, 1.0], drawn.2) - 22.5 / 4.0).abs() < 1e-3, "{:?}", drawn.2);
        assert_eq!(world.checksum(), sum, "every bit put back");
        assert_eq!(get(&world, thing, transform, "x"), 3.0);
        let written: Vec<_> = world.written_since(transform, mark).collect();
        assert_eq!(written, [thing], "and the row written again, so the renderer draws it again");
        // A thing that did not move is not written at all.
        let still = world.spawn();
        world.insert(still, transform).unwrap();
        world.moment(&mut before);
        let mark = world.mark();
        world.drawn_between(&mut before, 0.5, |_| ());
        assert_eq!(world.written_since(transform, mark).count(), 0);
        // At the step itself, and for a world put back from a copy, as it is.
        assert_eq!(world.drawn_between(&mut before, 1.0, |world| get(world, thing, transform, "x")), 3.0);
        let mut copy = world.clone();
        assert_eq!(copy.drawn_between(&mut before, 0.5, |world| get(world, thing, transform, "x")), 3.0);
    }

    #[test]
    fn what_was_not_there_went_back_or_jumped_is_drawn_as_it_is() {
        let (mut world, transform, pose) = world();
        let [walker, cut, restarted] = [(); 3].map(|()| {
            let e = world.spawn();
            world.insert(e, transform).unwrap();
            world.insert(e, pose).unwrap();
            e
        });
        set(&mut world, restarted, pose, "time", 1.5);
        let mut before = Moment::default();
        world.moment(&mut before);
        let new = world.spawn();
        world.insert(new, transform).unwrap();
        set(&mut world, new, transform, "x", 5.0);
        set(&mut world, walker, transform, "x", 0.1);
        set(&mut world, cut, transform, "z", -40.0);
        set(&mut world, restarted, pose, "time", 0.0);
        let drawn = world.drawn_between(&mut before, 0.5, |world| {
            [(walker, "x"), (new, "x"), (cut, "z")].map(|(e, field)| get(world, e, transform, field))
        });
        assert_eq!(drawn, [0.05, 5.0, -40.0]);
        assert_eq!(world.drawn_between(&mut before, 0.5, |world| get(world, restarted, pose, "time")), 0.0);
        // A slot used again by another thing is that other thing.
        world.despawn(walker);
        let other = world.spawn();
        world.insert(other, transform).unwrap();
        set(&mut world, other, transform, "x", 9.0);
        assert_eq!(world.drawn_between(&mut before, 0.5, |world| get(world, other, transform, "x")), 9.0);
    }

    /// A fade that begins is drawn from nothing, over the clip before going on; and in the
    /// step a script asks for one after the pose went on, from that clip whole.
    #[test]
    fn a_fade_begins_between_two_steps_with_the_clip_before_it() {
        let (mut world, _, pose) = world();
        let thing = world.spawn();
        world.insert(thing, pose).unwrap();
        world.set(thing, pose, "clip", Value::Str("walk".into())).unwrap();
        crate::pose_entities(&mut world, 1.0, &[], &[], &[thing]);
        let mut before = Moment::default();
        world.moment(&mut before);
        crate::pose_entities(&mut world, 1.0, &[], &[], &[thing]);
        world.set(thing, pose, "clip", Value::Str("jump".into())).unwrap();
        set(&mut world, thing, pose, "time", 0.0);
        set(&mut world, thing, pose, "fade", 4.0);
        let fade = |world: &World| {
            let Value::Str(from) = world.get(thing, pose, "from").unwrap() else { panic!() };
            (from, get(world, thing, pose, "from_time"), get(world, thing, pose, "blend"))
        };
        let (sum, begun) = (world.checksum(), crate::unbegun(&world, &[thing]));
        assert_eq!(begun, [thing]);
        let drawn =
            world.drawn_begun(&begun, |world| world.drawn_between(&mut before, 0.5, |world| fade(world)));
        assert_eq!(drawn, ("walk".into(), 1.5, 0.0));
        assert_eq!((world.checksum(), fade(&world)), (sum, (String::new(), 0.0, 1.0)), "put back");
        world.moment(&mut before);
        crate::pose_entities(&mut world, 1.0, &[], &[], &[thing]);
        assert_eq!(world.drawn_between(&mut before, 0.5, |world| fade(world)), ("walk".into(), 2.5, 0.125));
        assert!(crate::unbegun(&world, &[thing]).is_empty());
    }

    #[test]
    fn a_2d_angle_turns_the_short_way() {
        let mut world = World::new();
        let rotation = world.declare(Schema::new("Rotation").field("angle", Value::F32(0.0))).unwrap();
        let thing = world.spawn();
        world.insert(thing, rotation).unwrap();
        set(&mut world, thing, rotation, "angle", 350.0);
        let mut before = Moment::default();
        world.moment(&mut before);
        set(&mut world, thing, rotation, "angle", 10.0);
        let drawn = world.drawn_between(&mut before, 0.75, |world| get(world, thing, rotation, "angle"));
        assert_eq!(drawn, 5.0, "through 0, not back through 180");
    }
    /// While the game holds a pointer a camera is a look: drawn turned as its newest step
    /// left it, and placed between; with no pointer held it is turned between, as any thing.
    #[test]
    fn a_camera_is_drawn_turned_as_its_newest_step_while_a_pointer_is_held() {
        let (mut world, transform, _) = world();
        let camera = world.declare(Schema::new("Camera").field("fov", Value::F32(60.0))).unwrap();
        let eye = world.spawn();
        world.insert(eye, transform).unwrap();
        world.insert(eye, camera).unwrap();
        let mut before = Moment::default();
        world.moment(&mut before);
        set(&mut world, eye, transform, "x", 2.0);
        let q = quat::turn(30.0, 0.0, 0.0);
        for (field, n) in ["qx", "qy", "qz", "qw"].iter().zip(q) {
            set(&mut world, eye, transform, field, n as f32);
        }
        let drawn = |world: &mut World, before: &mut Moment| {
            world.drawn_between(before, 0.5, |world| {
                let turn = ["qx", "qy", "qz", "qw"].map(|field| f64::from(get(world, eye, transform, field)));
                (get(world, eye, transform, "x"), turn_angle([0.0, 0.0, 0.0, 1.0], turn))
            })
        };
        let (x, turned) = drawn(&mut world, &mut before);
        assert!(x == 1.0 && (turned - 15.0).abs() < 1e-3, "no pointer held: between ({x}, {turned})");
        world.capture(crate::input::PlayerId(0), true);
        let (x, turned) = drawn(&mut world, &mut before);
        assert!(
            x == 1.0 && (turned - 30.0).abs() < 1e-3,
            "held: placed between, turned as now ({x}, {turned})"
        );
        let sum = world.checksum();
        drawn(&mut world, &mut before);
        assert_eq!(world.checksum(), sum, "every bit put back");
        // Player 1's own camera is no look of player 0's mouse, and is one of their own.
        let whose = world.declare(crate::for_schema()).unwrap();
        world.insert(eye, whose).unwrap();
        world.set(eye, whose, "player", Value::I32(1)).unwrap();
        assert!((drawn(&mut world, &mut before).1 - 15.0).abs() < 1e-3, "player 0's pointer is held");
        world.capture(crate::input::PlayerId(1), true);
        assert!((drawn(&mut world, &mut before).1 - 30.0).abs() < 1e-3, "and player 1's");
    }

    /// What bends a body moves between two steps as the body does: a joint a `Bone` turns, a
    /// `Hand`'s point and hold, a `Layer`'s weight, a `Foot`; and a lamp.
    #[test]
    fn what_bends_a_body_is_drawn_between_and_put_back() {
        let (mut world, ..) = world();
        let limbs = [crate::hand_schema(), crate::foot_schema(), crate::gaze_schema()];
        let [hand, foot, gaze] = limbs.map(|schema| world.declare(schema).unwrap());
        let all = [crate::bone_schema(), crate::layer_schema()];
        let [bone, layer] = all.map(|schema| world.declare(schema).unwrap());
        let light = world.declare(Schema::new("Light").field("energy", Value::F32(1.0))).unwrap();
        let thing = world.spawn();
        for part in [bone, hand, layer, foot, gaze, light] {
            world.insert(thing, part).unwrap();
        }
        for part in [foot, gaze] {
            world.set(thing, part, "seen", Value::Bool(true)).unwrap();
        }
        let numbers = [
            (hand, "x"),
            (hand, "held"),
            (hand, "elbow"),
            (layer, "weight"),
            (foot, "y"),
            (light, "energy"),
            (gaze, "yaw"),
            (gaze, "head_pitch"),
            (gaze, "blinked"),
        ];
        let read = |world: &World| numbers.map(|(part, field)| get(world, thing, part, field));
        for (part, field) in numbers {
            set(&mut world, thing, part, field, 0.5);
        }
        let mut before = Moment::default();
        world.moment(&mut before);
        for (part, field) in numbers {
            set(&mut world, thing, part, field, 1.0);
        }
        let q = quat::turn(0.0, 40.0, 0.0);
        for (field, n) in ["qx", "qy", "qz", "qw"].iter().zip(q) {
            set(&mut world, thing, bone, field, n as f32);
        }
        let sum = world.checksum();
        let (drawn, turned, wrist) = world.drawn_between(&mut before, 0.5, |world| {
            let turn = |part| ["qx", "qy", "qz", "qw"].map(|field| f64::from(get(world, thing, part, field)));
            (read(world), turn_angle([0.0, 0.0, 0.0, 1.0], turn(bone)), turn(hand))
        });
        assert_eq!(drawn, [0.75; 9]);
        assert!((turned - 20.0).abs() < 1e-3, "{turned}");
        assert_eq!(wrist, [0.0; 4], "a wrist left as the pose has it still is");
        assert_eq!((world.checksum(), read(&world)), (sum, [1.0; 9]), "every bit put back");
        // Lids that opened wait for the next blink: they do not go through it backwards.
        world.moment(&mut before);
        set(&mut world, thing, gaze, "blinked", -3.0);
        assert_eq!(world.drawn_between(&mut before, 0.5, |world| read(world)[8]), -3.0);
        // A wrist first turned in this step is turned at once.
        world.moment(&mut before);
        set(&mut world, thing, hand, "qw", 1.0);
        set(&mut world, thing, hand, "x", 2.0);
        let drawn =
            world.drawn_between(&mut before, 0.5, |world| [get(world, thing, hand, "qw"), read(world)[0]]);
        assert_eq!(drawn, [1.0, 1.5]);
    }

    /// Numbers that are about something else than the step before are never drawn half way:
    /// another joint, another clip, another thing it is under, a foot first put down, a lamp lit.
    #[test]
    fn what_is_about_something_else_now_is_a_cut() {
        let (mut world, transform, pose) = world();
        let all = [crate::bone_schema(), crate::hand_schema(), crate::foot_schema(), crate::parent_schema()];
        let [bone, hand, foot, parent] = all.map(|schema| world.declare(schema).unwrap());
        let light = world.declare(Schema::new("Light").field("energy", Value::F32(0.0))).unwrap();
        let [thing, still] = [(); 2].map(|()| {
            let thing = world.spawn();
            for part in [transform, pose, bone, hand, foot, light] {
                world.insert(thing, part).unwrap();
            }
            world.set(thing, foot, "seen", Value::Bool(true)).unwrap();
            thing
        });
        world.set(thing, foot, "seen", Value::Bool(false)).unwrap();
        let numbers =
            [(transform, "x"), (pose, "time"), (bone, "x"), (hand, "x"), (foot, "x"), (light, "energy")];
        let read = |world: &World, thing| numbers.map(|(part, field)| get(world, thing, part, field));
        set(&mut world, still, light, "energy", 0.5);
        let mut before = Moment::default();
        world.moment(&mut before);
        for (thing, (part, field)) in [thing, still].iter().flat_map(|thing| numbers.map(|of| (*thing, of))) {
            set(&mut world, thing, part, field, 0.8);
        }
        world.insert(thing, parent).unwrap();
        world.set(thing, foot, "seen", Value::Bool(true)).unwrap();
        for (part, field) in [(pose, "clip"), (bone, "joint"), (hand, "to")] {
            world.set(thing, part, field, Value::Str("other".into())).unwrap();
        }
        let mut drawn = |world: &mut World| {
            world.drawn_between(&mut before, 0.5, |world| [thing, still].map(|thing| read(world, thing)))
        };
        let [cut, went] = drawn(&mut world);
        assert_eq!(cut, [0.8; 6]);
        assert_eq!(went, [0.4, 0.4, 0.4, 0.4, 0.4, 0.65], "one beside it that is about what it was");
        // Taken from under it again, or the rest of the world moved on, it is a cut once.
        world.moment(&mut before);
        set(&mut world, thing, transform, "x", 1.0);
        let x = |world: &mut World, before: &mut Moment| {
            world.drawn_between(before, 0.5, |world| get(world, thing, transform, "x"))
        };
        assert_eq!(x(&mut world, &mut before), 0.9);
        world.remove(thing, parent);
        assert_eq!(x(&mut world, &mut before), 1.0);
    }

    /// A fade that is over is of no clip any more, so its last step is drawn whole and never
    /// with a part of the model at rest; and a clip changed within a fade begins its own.
    #[test]
    fn a_fade_ends_whole_and_one_cut_short_begins_from_the_clip_it_cut() {
        let (mut world, _, pose) = world();
        let thing = world.spawn();
        world.insert(thing, pose).unwrap();
        let clip = |world: &mut World, name: &str, fade: f32| {
            world.set(thing, pose, "clip", Value::Str(name.into())).unwrap();
            set(world, thing, pose, "time", 0.0);
            set(world, thing, pose, "fade", fade);
        };
        let step = |world: &mut World| crate::pose_entities(world, 0.25, &[], &[], &[thing]);
        let mut before = Moment::default();
        let blend = |world: &mut World, before: &mut Moment| {
            world.drawn_between(before, 0.5, |world| get(world, thing, pose, "blend"))
        };
        clip(&mut world, "walk", 0.0);
        step(&mut world);
        clip(&mut world, "run", 2.0);
        step(&mut world);
        world.moment(&mut before);
        // An eighth into the fade another clip comes with a fade so short that it is past that.
        clip(&mut world, "jump", 0.5);
        step(&mut world);
        assert_eq!(get(&world, thing, pose, "blend"), 0.5);
        assert_eq!(blend(&mut world, &mut before), 0.25, "from nothing, not from the eighth");
        world.moment(&mut before);
        step(&mut world);
        assert_eq!(world.get(thing, pose, "from").unwrap(), Value::Str(String::new()));
        assert_eq!(blend(&mut world, &mut before), 1.0);
    }
}
