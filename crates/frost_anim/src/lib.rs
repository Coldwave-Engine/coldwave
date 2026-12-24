//! Coldwave layer 3: animation. Sprite clips that send events, and tweens of any number
//! field, stepped once per fixed step after the scripts.
//!
//! Like every subsystem it knows no other: it reads and writes components by name, so a
//! clip moves the part of a picture a `Sprite` shows without this crate seeing the
//! renderer, and a tween changes whatever field it is pointed at. Everything it keeps
//! between steps is in the world (`Clip`, `Tween`), so the checksum covers it and a
//! recording plays it back.
#![doc = include_str!("../reference.md")]

mod ease;
mod error;
mod keys;
mod reach;

use frost_core::{ComponentId, Entity, Handle, Schema, Value, World, WorldError};

pub use ease::EASES;

/// The words `Tween.loop` holds: once, from the start again for ever, there and back for ever.
const LOOPS: [&str; 3] = ["", "restart", "pingpong"];
pub use error::AnimError;
pub use keys::Keys;

/// Animation as a game's author reads it, in Markdown: the two components, clips in the
/// project file, the easings. This crate's documentation includes it and `frost reference`
/// prints it; a test checks its tables against what [`Animator::new`] declares.
pub const REFERENCE: &str = include_str!("../reference.md");

/// The order a clip shows its frames in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// First to last.
    #[default]
    Forward,
    /// Last to first.
    Reverse,
    /// First to last and back, each end once: 0 1 2 1 0 1 2 ..., or 0 1 2 1 0 and done.
    PingPong,
}

/// The words a clip's `order` is written in, in [`Order`]'s order.
pub const ORDERS: [&str; 3] = ["forward", "reverse", "pingpong"];

/// A run of frames: equal cells on one picture, left to right, or frames of an atlas by
/// name.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// The name an entity plays it by.
    pub name: String,
    /// The picture, as a sprite names one. Empty leaves the sprite's picture as it is.
    pub image: String,
    /// The width and height of one frame, in image pixels.
    pub frame: (i32, i32),
    /// The left and top of the first frame, in image pixels.
    pub at: (i32, i32),
    /// How many frames, 1 or more: with `frames`, how many it names.
    pub count: u32,
    /// Frames a second.
    pub fps: f32,
    /// Whether it starts again after its last frame. A clip that does not stays on its
    /// last frame.
    pub looped: bool,
    /// Events sent when a frame comes up: the frame, counted from 0, and the event's name.
    pub events: Vec<(u32, String)>,
    /// The event sent when a clip that does not loop has shown its last frame for its
    /// time. Empty sends none.
    pub end: String,
    /// The frames of the atlas `image` it shows, by name, in its order: the sprite's
    /// `frame` is written, not its `src_*`. Empty for equal cells.
    pub frames: Vec<String>,
    /// The order it shows them in.
    pub order: Order,
    /// A clip of keys: the bones it moves and how (`keys.rs`). Such a clip is one frame as
    /// long as its keys (`count` 1, `fps` one over their seconds) and writes no `Sprite`.
    /// Empty for a clip of frames.
    pub keys: Vec<Keys>,
}

impl Clip {
    /// How many frames are shown before it starts again (or ends): its count, or there
    /// and back for ping-pong, each end once when it loops and the first twice when not. One
    /// at least: a clip has no frames while its atlas is refused, and `frost check` goes on.
    fn shown(&self) -> u32 {
        let count = self.count.max(1);
        match self.order {
            Order::Forward | Order::Reverse => count,
            Order::PingPong if self.looped => (2 * count - 2).max(1),
            Order::PingPong => 2 * count - 1,
        }
    }

    /// How long it plays before it starts again (or ends), in seconds at speed 1: what a
    /// state's `done` waits for (`frost_core::act`).
    pub fn seconds(&self) -> f32 {
        // A clip of keys lasts until its last key, as it is written: its rate, one over
        // that, gives it back rounded, a little short of the last key.
        match self.keys.iter().map(Keys::seconds).reduce(f32::max) {
            Some(last) => last,
            None => self.shown() as f32 / self.fps,
        }
    }

    /// Its frames, counted from 0, in the order shown before it starts again (or ends):
    /// a ping-pong clip's there and back laid out.
    pub fn sequence(&self) -> Vec<u32> {
        let shown = if self.count == 0 { 0 } else { self.shown() };
        (0..shown).map(|at| self.frame_at(at)).collect()
    }

    /// The frame shown at place `at` of [`Clip::shown`].
    fn frame_at(&self, at: u32) -> u32 {
        let count = self.count.max(1);
        match self.order {
            Order::Forward => at,
            Order::Reverse => count - 1 - at,
            Order::PingPong if at < count => at,
            Order::PingPong => 2 * count - 2 - at,
        }
    }
}

const DECLARED: &str = "Animator::new declared this field";

/// The rounds a looped clip's time is taken back by one at a time in a step: far more than a
/// game gives (a clip started 30 seconds into a round of a fifth of one takes 150), so every
/// recorded game keeps its times; past them, by the remainder.
const ROUNDS: u32 = 1 << 16;

/// What one playing clip does this step, worked out before anything is written.
struct Shown {
    entity: Entity,
    clip: usize,
    time: f32,
    frame: u32,
}

/// What one tween does this step.
/// What each tween row names, worked out once and again only when a row's component,
/// field or easing (or which rows there are) changes: the field, and whether it is whole,
/// `None` where it does not resolve; the easing's place in [`EASES`], `None` where none
/// has that name; and what its other texts say ([`TIMER`] and the rest), so a step reads
/// no text of a tween. With the versions of `Tween.component`, `.field`, `.ease`, `.loop`
/// and `.done` it was worked out at.
#[derive(Default)]
struct Resolved {
    stamp: [u64; 5],
    fields: Vec<Option<(Handle, frost_core::FieldType)>>,
    eases: Vec<Option<u8>>,
    says: Vec<u8>,
}

/// A row of no component and no field that names an event: a timer.
const TIMER: u8 = 1;
/// It names an event to send when it is over.
const DONE: u8 = 2;
/// It has a `loop`: it starts again when its time is up.
const AGAIN: u8 = 4;
/// Its `loop` is "pingpong".
const PINGPONG: u8 = 8;

/// What one tween does this step: kept small, a game may have a hundred thousand.
#[derive(Clone, Copy)]
struct Moved {
    tween: Entity,
    /// The entity to write (`write`), or the thing a timer rings about (`about`).
    target: Entity,
    /// The field to write, and the type of number it holds.
    field: Option<(Handle, frost_core::FieldType)>,
    /// What the field comes to, before it is made the field's type.
    now: f32,
    time: f32,
    /// The tween is over: it goes, after its `done` event.
    over: bool,
    /// A tween that goes back and forth has reached an end and turns.
    turn: bool,
    /// It names an event to send when it is over.
    done: bool,
    /// A timer (a tween of no field) that rings this step: its `done` event is sent
    /// about `target` when `about`, or about nothing.
    rings: bool,
    about: bool,
}

impl Moved {
    /// A tween whose thing is gone: it goes, and writes nothing.
    fn gone(tween: Entity) -> Self {
        Self {
            tween,
            target: tween,
            field: None,
            now: 0.0,
            time: 0.0,
            over: true,
            turn: false,
            done: false,
            rings: false,
            about: false,
        }
    }
}

/// Steps the clips and tweens of a world.
pub struct Animator {
    clips: Vec<Clip>,
    clip: ComponentId,
    tween: ComponentId,
    // Kept between steps so that a step asks for no memory once they have grown.
    shown: Vec<Shown>,
    fired: Vec<(Option<Entity>, String, Option<Value>)>,
    moved: Vec<Moved>,
    tweens: Vec<Entity>,
    resolved: Resolved,
    /// The bones' turns a step's `Reach`es work out (`reach.rs`).
    reached: Vec<(Entity, f32)>,
}

impl Animator {
    /// Declares `Clip`, `Tween` and `Reach` on `world` and keeps the game's clips.
    pub fn new(world: &mut World, clips: Vec<Clip>) -> Result<Self, WorldError> {
        let clip = world.declare(
            Schema::new("Clip")
                .field("name", Value::Str(String::new()))
                .field("time", Value::F32(0.0))
                .field("speed", Value::F32(1.0))
                .field("frame", Value::I32(0)),
        )?;
        let tween = world.declare(
            Schema::new("Tween")
                .field("slot", Value::I32(0))
                .field("generation", Value::I32(0))
                .field("component", Value::Str(String::new()))
                .field("field", Value::Str(String::new()))
                .field("from", Value::F32(0.0))
                .field("to", Value::F32(0.0))
                .field("time", Value::F32(0.0))
                .field("seconds", Value::F32(1.0))
                .field("ease", Value::Str("linear".to_owned()))
                .words("ease", &EASES)
                .field("loop", Value::Str(String::new()))
                .words("loop", &LOOPS)
                .field("done", Value::Str(String::new())),
        )?;
        world.declare(reach::schema())?;
        Ok(Self {
            clips,
            clip,
            tween,
            shown: Vec::new(),
            fired: Vec::new(),
            moved: Vec::new(),
            tweens: Vec::new(),
            resolved: Resolved::default(),
            reached: Vec::new(),
        })
    }

    /// The game's clips, in the order given.
    pub fn clips(&self) -> &[Clip] {
        &self.clips
    }

    /// Keeps one more clip, made as the game loads (an Aseprite file's tag), after those
    /// given to [`Animator::new`]. Inline, so a program that never calls it (a player)
    /// compiles nothing of it.
    #[inline]
    pub fn add(&mut self, clip: Clip) {
        self.clips.push(clip);
    }

    /// Gives the clip called `name` the atlas frames it shows, by name, in its order: how
    /// many it has from then on. Nothing for a name no clip has, or no frames.
    pub fn set_frames(&mut self, name: &str, frames: Vec<String>) {
        if let Some(clip) =
            self.clips.iter_mut().find(|clip| clip.name == name).filter(|_| !frames.is_empty())
        {
            clip.count = frames.len() as u32;
            clip.frames = frames;
        }
    }

    /// One fixed step of `dt` seconds: every playing clip moves on and shows its frame,
    /// every `Reach` turns its arm toward its target, then every tween writes its field. Entities are taken in the order the world
    /// keeps them, so the same world steps the same way everywhere. Events sent here
    /// are kept for the scripts of the next step ([`World::keep_events`]).
    pub fn step(&mut self, world: &mut World, dt: f32) -> Result<(), AnimError> {
        world.keep_events();
        self.fired.clear();
        self.play(world, dt)?;
        reach::step(world, &mut self.reached);
        self.tween(world, dt)?;
        for (entity, name, value) in self.fired.drain(..) {
            let id = world.declare_event(&name);
            world.send(id, entity, value);
        }
        Ok(())
    }

    /// Finds what would stop every step, without stepping: an entity that plays a clip
    /// the game does not have, or a tween that names no field, a field that is not a
    /// number, or an easing that is not one.
    pub fn check(&self, world: &World) -> Result<(), AnimError> {
        let names = world.column_str(self.clip, "name").expect(DECLARED);
        if let Some((entity, name)) = world
            .entities(self.clip)
            .zip(names)
            .find(|(_, name)| !name.is_empty() && self.find(name).is_none())
        {
            return Err(self.no_clip(world, entity, name));
        }
        // Every bone a clip of keys moves, for each thing playing one.
        for (entity, name) in world.entities(self.clip).zip(names) {
            let Some(clip) = self.find(name).map(|at| &self.clips[at]) else { continue };
            for track in &clip.keys {
                keys::aim(world, entity, &clip.name, track)?;
            }
        }
        reach::check(world)?;
        let text = |field| world.column_str(self.tween, field).expect(DECLARED);
        let (components, fields, eases) = (text("component"), text("field"), text("ease"));
        let dones = text("done");
        for (row, tween) in world.entities(self.tween).enumerate() {
            let (component, field) = (&components[row], &fields[row]);
            let empty = match (component.is_empty(), field.is_empty()) {
                (false, false) => None,
                // A timer: it writes nothing, and sends its event.
                (true, true) if !dones[row].is_empty() => continue,
                (true, true) => Some("its `component` and its `field` are empty"),
                (true, false) => Some("its `component` is empty"),
                (false, true) => Some("its `field` is empty"),
            };
            if let Some(empty) = empty {
                return Err(AnimError::Aimless { entity: called(world, tween), empty });
            }
            number_field(world, component, field)?;
            ease::ease(&eases[row], 0.0).ok_or_else(|| AnimError::NoEase { ease: eases[row].clone() })?;
        }
        Ok(())
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|clip| clip.name == name)
    }

    fn no_clip(&self, world: &World, entity: Entity, name: &str) -> AnimError {
        AnimError::NoClip {
            entity: called(world, entity),
            clip: name.to_owned(),
            known: self.clips.iter().map(|clip| clip.name.clone()).collect(),
        }
    }

    fn play(&mut self, world: &mut World, dt: f32) -> Result<(), AnimError> {
        self.shown.clear();
        let names = world.column_str(self.clip, "name").expect(DECLARED);
        let times = world.column_f32(self.clip, "time").expect(DECLARED);
        let speeds = world.column_f32(self.clip, "speed").expect(DECLARED);
        for (row, entity) in world.entities(self.clip).enumerate() {
            if names[row].is_empty() {
                continue;
            }
            let Some(at) = self.find(&names[row]) else {
                return Err(self.no_clip(world, entity, &names[row]));
            };
            let clip = &self.clips[at];
            let shown = clip.shown();
            let (before, length) = (times.at(row), clip.seconds());
            let mut time = before + dt * speeds.at(row).max(0.0);
            // The frames that come up in this step: those whose start lies in it. The
            // first frame comes up in the step a clip starts.
            let first = if before == 0.0 { 0 } else { (before * clip.fps) as u32 + 1 };
            let last = (time * clip.fps) as u32;
            // A clip sped up past sense still sends each of its events at most twice.
            for up in first..=last.min(first + 2 * shown) {
                if !clip.looped && up >= shown {
                    break;
                }
                let frame = clip.frame_at(up % shown);
                for (_, name) in clip.events.iter().filter(|(on, _)| *on == frame) {
                    self.fired.push((Some(entity), name.clone(), Some(Value::I32(frame as i32))));
                }
            }
            if clip.looped {
                // Kept small, so that an hour in it is as exact as its first second. A round
                // too short for a step to take away (a clip of keys a moment long, a speed past
                // sense) is found by the remainder: the loop never stands still.
                for _ in 0..ROUNDS {
                    if time < 2.0 * length || time - length == time {
                        break;
                    }
                    time -= length;
                }
                if time >= 2.0 * length {
                    time = length + time % length;
                }
            } else if time >= length {
                if before < length && !clip.end.is_empty() {
                    self.fired.push((Some(entity), clip.end.clone(), None));
                }
                time = length;
            }
            let place = ((time * clip.fps) as u32).min(if clip.looped { u32::MAX } else { shown - 1 });
            self.shown.push(Shown { entity, clip: at, time, frame: clip.frame_at(place % shown) });
        }
        let sprite = world.component("Sprite");
        for shown in &self.shown {
            let clip = &self.clips[shown.clip];
            write(world, shown.entity, self.clip, "time", Value::F32(shown.time));
            write(world, shown.entity, self.clip, "frame", Value::I32(shown.frame as i32));
            if !clip.keys.is_empty() {
                // A clip of keys goes round as a clip of frames does: its time in this round.
                let seconds = clip.seconds();
                let time = if clip.looped { shown.time % seconds } else { shown.time.min(seconds) };
                keys::pose(world, shown.entity, &clip.name, &clip.keys, time);
                continue;
            }
            let Some(sprite) = sprite.filter(|sprite| world.has(shown.entity, *sprite)) else { continue };
            let part = match clip.frames.get(shown.frame as usize) {
                // A frame of an atlas, by name, whole.
                Some(name) => {
                    let row = world.row(shown.entity, sprite);
                    let now = world.column_str(sprite, "frame").zip(row).map(|(frames, row)| &frames[row]);
                    if now.is_some_and(|now| now != name) {
                        write(world, shown.entity, sprite, "frame", Value::Str(name.clone()));
                    }
                    [("src_x", 0), ("src_y", 0), ("src_w", 0), ("src_h", 0)]
                }
                None => {
                    let left = clip.at.0 + shown.frame as i32 * clip.frame.0;
                    [("src_x", left), ("src_y", clip.at.1), ("src_w", clip.frame.0), ("src_h", clip.frame.1)]
                }
            };
            for (field, value) in part {
                write(world, shown.entity, sprite, field, Value::I32(value));
            }
            let row = world.row(shown.entity, sprite);
            let image = world.column_str(sprite, "image").zip(row).map(|(images, row)| &images[row]);
            if !clip.image.is_empty() && image.is_some_and(|image| *image != clip.image) {
                write(world, shown.entity, sprite, "image", Value::Str(clip.image.clone()));
            }
        }
        Ok(())
    }

    fn tween(&mut self, world: &mut World, dt: f32) -> Result<(), AnimError> {
        self.moved.clear();
        self.tweens.clear();
        self.tweens.extend(world.entities(self.tween));
        resolve(world, self.tween, &mut self.resolved);
        moves(world, self.tween, dt, &self.tweens, &self.resolved, &mut self.moved)?;
        let field = |name| world.field(self.tween, name).expect(DECLARED);
        let (time_at, from_at, to_at) = (field("time"), field("from"), field("to"));
        for at in 0..self.moved.len() {
            let Moved { tween, target, field, now, time, over, turn, done, rings, about } = self.moved[at];
            if rings {
                self.fired.push((about.then_some(target), text_of(world, tween, self.tween, "done"), None));
            }
            if let Some((field, kind)) = field {
                let value = match kind {
                    frost_core::FieldType::I32 => Value::I32(now.round() as i32),
                    frost_core::FieldType::U32 => Value::U32(now.round() as u32),
                    frost_core::FieldType::F64 => Value::F64(f64::from(now)),
                    _ => Value::F32(now),
                };
                put(world, target, field, value);
                if over && done {
                    let done = text_of(world, tween, self.tween, "done");
                    self.fired.push((Some(target), done, None));
                }
            }
            if over {
                world.despawn(tween);
                continue;
            }
            put(world, tween, time_at, Value::F32(time.max(0.0)));
            if turn {
                if let (Some(from), Some(to)) = (world.value(tween, from_at), world.value(tween, to_at)) {
                    put(world, tween, from_at, to);
                    put(world, tween, to_at, from);
                }
            }
        }
        Ok(())
    }
}

/// Brings `resolved` up to date with the tween rows: by name only when one of the names
/// changed since the last step.
fn resolve(world: &World, kind: ComponentId, resolved: &mut Resolved) {
    let version = |field| world.version(kind, field).expect(DECLARED);
    let stamp = [version("component"), version("field"), version("ease"), version("loop"), version("done")];
    if resolved.stamp == stamp && resolved.eases.len() == world.len(kind) {
        return;
    }
    let text = |field| world.column_str(kind, field).expect(DECLARED);
    let (components, fields, eases) = (text("component"), text("field"), text("ease"));
    let (repeats, dones) = (text("loop"), text("done"));
    resolved.stamp = stamp;
    resolved.says.clear();
    resolved.says.extend((0..components.len()).map(|row| {
        let done = !dones[row].is_empty();
        let timer = done && components[row].is_empty() && fields[row].is_empty();
        let again = !repeats[row].is_empty();
        let say = |said: bool, what: u8| if said { what } else { 0 };
        say(timer, TIMER) | say(done, DONE) | say(again, AGAIN) | say(repeats[row] == "pingpong", PINGPONG)
    }));
    resolved.eases.clear();
    resolved.eases.extend(eases.iter().map(|name| ease::find(name)));
    resolved.fields.clear();
    // Most tweens are of the same field as the one before.
    let mut last: Option<(usize, Option<(Handle, frost_core::FieldType)>)> = None;
    for row in 0..components.len() {
        let same = last.filter(|&(was, _)| components[was] == components[row] && fields[was] == fields[row]);
        let field = match same {
            Some((_, field)) => field,
            None => number_field(world, &components[row], &fields[row]).ok(),
        };
        last = Some((row, field));
        resolved.fields.push(field);
    }
}

/// Works out what the tweens do this step, into `moved`: `tweens` is every entity
/// with a `Tween`, as the world keeps them. It reads the world and writes nothing.
fn moves(
    world: &World,
    kind: ComponentId,
    dt: f32,
    tweens: &[Entity],
    resolved: &Resolved,
    moved: &mut Vec<Moved>,
) -> Result<(), AnimError> {
    let whole = |field| world.column_i32(kind, field).expect(DECLARED);
    let number = |field| world.column_f32(kind, field).expect(DECLARED);
    let text = |field| world.column_str(kind, field).expect(DECLARED);
    let (slots, generations) = (whole("slot"), whole("generation"));
    let (froms, tos, times, lasts) = (number("from"), number("to"), number("time"), number("seconds"));
    for (row, &tween) in tweens.iter().enumerate() {
        let says = resolved.says[row];
        if says & TIMER != 0 {
            moved.push(timer(
                world,
                tween,
                dt,
                (slots.at(row), generations.at(row)),
                times.at(row),
                lasts.at(row),
                says & AGAIN != 0,
            ));
            continue;
        }
        let target = world.entity_at(slots.at(row) as u32);
        let Some(target) = target.filter(|target| target.generation() == generations.at(row) as u32) else {
            moved.push(Moved::gone(tween));
            continue;
        };
        // One that did not resolve is asked again, by name: a component declared since
        // makes it resolve, and otherwise it says why it does not.
        let (field, kind) = match resolved.fields[row] {
            Some(field) => field,
            None => number_field(world, &text("component")[row], &text("field")[row])?,
        };
        let time = times.at(row) + dt;
        let over = time >= lasts.at(row);
        let along = if over { 1.0 } else { time / lasts.at(row) };
        let which =
            resolved.eases[row].ok_or_else(|| AnimError::NoEase { ease: text("ease")[row].clone() })?;
        let eased = ease::at(which, along);
        // The end is the end exactly, whatever the easing's last bit says.
        let now = if over { tos.at(row) } else { froms.at(row) + (tos.at(row) - froms.at(row)) * eased };
        let again = over && says & AGAIN != 0;
        moved.push(Moved {
            tween,
            target,
            // A target that has lost the component is left alone, and the tween waits.
            field: world.has(target, field.component()).then_some((field, kind)),
            now,
            time: if again { time - lasts.at(row).max(dt) } else { time },
            over: over && !again,
            turn: again && says & PINGPONG != 0,
            done: says & DONE != 0,
            rings: false,
            about: false,
        });
    }
    Ok(())
}

/// What a timer does this step: a `Tween` of no component and no field, which writes
/// nothing and sends its `done` event when its time is up, about the thing it names (a
/// slot below 0 names none), and again each `seconds` with a `loop`. One whose thing is
/// gone goes, as a tween does.
fn timer(
    world: &World,
    tween: Entity,
    dt: f32,
    (slot, generation): (i32, i32),
    time: f32,
    last: f32,
    again: bool,
) -> Moved {
    let about = match slot {
        ..0 => None,
        slot => match world.entity_at(slot as u32).filter(|thing| thing.generation() == generation as u32) {
            Some(thing) => Some(thing),
            None => return Moved::gone(tween),
        },
    };
    let time = time + dt;
    let rang = time >= last;
    let again = rang && again;
    Moved {
        time: if again { time - last.max(dt) } else { time },
        over: rang && !again,
        rings: rang,
        target: about.unwrap_or(tween),
        about: about.is_some(),
        ..Moved::gone(tween)
    }
}

/// The field a tween names, and its numeric type; refused when it is
/// not there or holds no number.
fn number_field(
    world: &World,
    component: &str,
    field: &str,
) -> Result<(Handle, frost_core::FieldType), AnimError> {
    let missing =
        |problem| AnimError::NoField { component: component.to_owned(), field: field.to_owned(), problem };
    let kind = world.component(component).ok_or_else(|| missing("and no component has that name"))?;
    let named = world.schema(kind).fields().iter().find(|named| named.name == field);
    let field_type = match named.ok_or_else(|| missing("and the component has no such field"))?.default {
        ref value @ (Value::F32(_) | Value::I32(_) | Value::F64(_) | Value::U32(_)) => value.field_type(),
        Value::Bool(_) | Value::Str(_) => return Err(missing("which is not a number")),
    };
    Ok((world.field(kind, field).expect("found just above"), field_type))
}

/// The text field a clip's keys of text name, refused when it is not there or holds no text.
fn text_field(
    world: &World,
    component: &str,
    field: &str,
) -> Result<(Handle, frost_core::FieldType), AnimError> {
    let missing =
        |problem| AnimError::NoField { component: component.to_owned(), field: field.to_owned(), problem };
    let kind = world.component(component).ok_or_else(|| missing("and no component has that name"))?;
    let named = world.schema(kind).fields().iter().find(|named| named.name == field);
    match named.ok_or_else(|| missing("and the component has no such field"))?.default {
        Value::Str(_) => {
            Ok((world.field(kind, field).expect("found just above"), frost_core::FieldType::Str))
        }
        _ => Err(missing("which is not a text, and the keys are texts")),
    }
}

/// Writes a resolved field, and only when the value is another.
fn put(world: &mut World, entity: Entity, field: Handle, value: Value) {
    world.put_changed(entity, field, &value);
}

/// An entity as a message names it: its name, or its slot and generation.
fn called(world: &World, entity: Entity) -> String {
    match world.name_of(entity) {
        Some(name) => format!("`{name}`"),
        None => format!("the entity e{}.{}", entity.index(), entity.generation()),
    }
}

/// A text field of a living entity that has the component.
fn text_of(world: &World, entity: Entity, component: ComponentId, field: &str) -> String {
    match world.get(entity, component, field) {
        Ok(Value::Str(text)) => text,
        _ => String::new(),
    }
}

/// Writes a field this crate has checked is there and of this type, and only when the
/// value is another: a write marks the component as changed.
fn write(world: &mut World, entity: Entity, component: ComponentId, field: &str, value: Value) {
    if world.get(entity, component, field).as_ref() != Ok(&value) {
        // The entity, the component and the field's type were all checked by the caller.
        let _ = world.set(entity, component, field, value);
    }
}
