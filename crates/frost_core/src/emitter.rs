//! Particles: an `Emitter` says what a thing's specks look like, a script's `emit(thing,
//! n)` lets n of them go, and the renderer draws them. An emitter with a `rate` lets them
//! go by itself, that many a second.
//!
//! An emit makes one entity, a `Burst` (as a tween is one), at the emitter's place in the
//! world and with its look copied, so the emitter may move or change after and the specks
//! already let go fly on as they were. The engine ages every burst a step at a time after
//! the scripts ([`age`]) and takes it away when its specks' life is over. The emitter's
//! `fired` counts every speck it ever let go: it numbers them, and it is game state, in the
//! checksum and a snapshot. So is `owed`, the part of a speck a `rate` has not yet let go.
//!
//! The specks are not in the world. Speck `i` of a burst is worked out from the burst's
//! `seed`, its number (`first + i`) and the burst's age alone ([`specks`]): where in the
//! emitter's `shape` it sets off, which way it goes (within `spread` degrees of the thing's
//! up, or out from the middle of a circle or a ring), how fast (half to all of `speed`),
//! and so where it is: launched, slowed by `drag`, pushed by `gravity` and out by `radial`,
//! and turned about the emitter's place by `vortex` (`flight`). How big, what colour and
//! how much of it is left follow its life, from `size` and `color` to `size_end` and
//! `color_end` and less by `fade`, or along the curves `sizes`, `colors` and `alphas`; a
//! `trail` is where it was over that many seconds before. So a moment put back, seeked
//! to or played on another machine draws the same specks, and drawing them writes
//! nothing. Worked in 64 bits with `libm`.

mod flight;
mod presets;
#[cfg(test)]
mod tests;

use crate::quat::{self, Quat};
use crate::{Entity, Schema, Value, World};

/// The component that says what a thing's specks look like.
pub const EMITTER: &str = "Emitter";
/// The component of one emit's specks.
pub const BURST: &str = "Burst";
/// The most specks alive at once in a game.
pub const MOST_SPECKS: i64 = 16384;
/// The points of a speck's trail, the speck's own place the last.
pub const TRAIL_POINTS: usize = 8;

/// The look an emitter gives its specks and a burst keeps: name, default.
const LOOK: [(&str, f32); 9] = [
    ("life", 1.0),
    ("speed", 3.0),
    ("spread", 30.0),
    ("gravity", 0.0),
    ("size", 0.2),
    ("size_end", 0.0),
    ("add", 1.0),
    ("fade", 0.0),
    ("soft", 0.0),
];

/// The numbers of the look added later, each 0 by default: how it is slowed, pushed and
/// turned, its own turn and spin, its trail, the size of its shape, and how far before a
/// surface it fades out in 3D.
const MOVES: [&str; 9] = ["drag", "radial", "vortex", "turn", "spin", "trail", "w", "h", "depth_fade"];

/// The texts of the look added later, each empty by default: its shape, its curves, its
/// picture.
const WORDS: [&str; 8] = ["shape", "sizes", "colors", "alphas", "speeds", "image", "frame", "clip"];

/// The numbers of how a 3D speck's light is made, added later: name, default. `glow` its
/// light times this (above 1, into the bloom); `core`, `shade` and the erode from `erode` to
/// `erode_end` over its life read its picture as an effect sheet: red its shape, green its
/// hot core, blue the order it dissolves in, alpha its dark halo. `lit` how much of it shows
/// the light that reaches it in place of its own.
const MATERIAL: [(&str, f32); 6] =
    [("glow", 1.0), ("core", 0.0), ("shade", 0.0), ("erode", 0.0), ("erode_end", 0.0), ("lit", 0.0)];

/// How a 3D speck faces, added later: `face` (empty or `"eye"` the eye, `"velocity"` along
/// the way it flies, stretched over `stretch` seconds of it, `"ground"` lying on what is
/// under it), each empty or 0 by default.
const FACING: [&str; 2] = ["face", "stretch"];

/// The words `face` holds.
pub const FACES: [&str; 3] = ["eye", "velocity", "ground"];

/// A sheet of cells a speck's picture is cut in, across and down, each 1 by default: one
/// cell, the whole picture.
const SHEET: [&str; 2] = ["cells_across", "cells_down"];

/// The `Emitter` component: declared in every game.
pub fn emitter_schema() -> Schema {
    let schema = Schema::new(EMITTER).field("fired", Value::I32(0)).field("seed", Value::I32(0));
    let schema = look(schema).field("rate", Value::F32(0.0)).field("owed", Value::F32(0.0));
    let schema = schema.field("preset", Value::Str(String::new())).presets(
        "preset",
        presets::PRESETS,
        &presets::NAMES,
    );
    ["rate", "owed", "preset"].into_iter().fold(added(schema), Schema::added)
}

/// The `Burst` component: declared in every game.
pub fn burst_schema() -> Schema {
    let schema = Schema::new(BURST)
        .field("first", Value::I32(0))
        .field("count", Value::I32(0))
        .field("seed", Value::I32(0))
        .field("time", Value::F32(0.0));
    added(look(schema))
}

fn look(schema: Schema) -> Schema {
    let schema =
        LOOK.iter().fold(schema, |schema, (name, default)| schema.field(*name, Value::F32(*default)));
    let schema = schema
        .color("color", 0xffd080)
        .color("color_end", 0x000000)
        .field("layer", Value::I32(0))
        .field("model", Value::Str(String::new()));
    let schema = MOVES.into_iter().fold(schema, |schema, name| schema.field(name, Value::F32(0.0)));
    let schema =
        MATERIAL.iter().fold(schema, |schema, (name, default)| schema.field(*name, Value::F32(*default)));
    let schema = WORDS.into_iter().fold(schema, |schema, name| schema.field(name, Value::Str(String::new())));
    let schema = SHEET.into_iter().fold(schema, |schema, name| schema.field(name, Value::I32(1)));
    schema.field("face", Value::Str(String::new())).words("face", &FACES).field("stretch", Value::F32(0.0))
}

/// The look's fields added after the first: no recorded checksum moves while they hold
/// their defaults.
fn added(schema: Schema) -> Schema {
    let material = MATERIAL.map(|(name, _)| name);
    let added = ["fade", "soft", "model"]
        .into_iter()
        .chain(MOVES)
        .chain(material)
        .chain(WORDS)
        .chain(SHEET)
        .chain(FACING);
    added.fold(schema, Schema::added)
}

fn number(world: &World, entity: Entity, component: crate::ComponentId, field: &str) -> f64 {
    match world.get(entity, component, field) {
        Ok(Value::F32(n)) => f64::from(n),
        Ok(Value::I32(n)) => f64::from(n),
        _ => 0.0,
    }
}

fn text(world: &World, entity: Entity, component: crate::ComponentId, field: &str) -> String {
    match world.get(entity, component, field) {
        Ok(Value::Str(text)) => text,
        _ => String::new(),
    }
}

/// Why an emitter's shape or a curve cannot be read (`E0563`), or nothing.
fn unread(world: &World, emitter: Entity, part: crate::ComponentId) -> Option<String> {
    let face = text(world, emitter, part, "face");
    if Face::read(&face).is_none() {
        return Some(format!(
            "E0563: an `Emitter` has the face \"{face}\", which is none of {}",
            FACES.map(|word| format!("\"{word}\"")).join(", ")
        ));
    }
    let shape = text(world, emitter, part, "shape");
    if flight::Shape::read(&shape).is_none() {
        return Some(format!(
            "E0563: an `Emitter` has the shape \"{shape}\", which is none of {}",
            flight::SHAPES.map(|word| format!("\"{word}\"")).join(", ")
        ));
    }
    ["sizes", "colors", "alphas", "speeds"].into_iter().find_map(|curve| {
        let error = flight::keys(&text(world, emitter, part, curve), curve == "colors").err()?;
        Some(format!("E0563: an `Emitter`'s `{curve}` cannot be read: {error}"))
    })
}

/// The specks alive in every burst.
fn alive(world: &World, burst: crate::ComponentId) -> i64 {
    world.entities(burst).map(|made| number(world, made, burst, "count") as i64).sum()
}

/// Lets `count` specks of `emitter` go: a `Burst` made at its place in the world, with its
/// look, numbered from its `fired`, which grows by `count`. The message of a refusal starts
/// with its code: `E0561` a thing with no `Emitter`, `E0562` a count that is not a whole
/// number from 1, `E0560` more than [`MOST_SPECKS`] alive at once, `E0563` a shape or a
/// curve that cannot be read.
pub fn emit(world: &mut World, emitter: Entity, count: f64) -> Result<Entity, String> {
    let (Some(part), Some(burst), Some(transform)) =
        (world.component(EMITTER), world.component(BURST), world.component("Transform"))
    else {
        return Err("E0561: this game has no `Emitter`".to_owned());
    };
    if !world.has(emitter, part) {
        return Err("E0561: `emit` was given a thing with no `Emitter`: give the thing an `Emitter` part, which says how its specks look, and emit from it".to_owned());
    }
    if !(count.fract() == 0.0 && (1.0..=MOST_SPECKS as f64).contains(&count)) {
        return Err(format!(
            "E0562: `emit` was given {count} specks, but it lets go a whole number of them from 1 to {MOST_SPECKS}"
        ));
    }
    let alive = alive(world, burst) + count as i64;
    if alive > MOST_SPECKS {
        return Err(format!(
            "E0560: this emit would have {alive} specks alive at once, and a game has at most {MOST_SPECKS}: let fewer go, or give them a shorter `life`"
        ));
    }
    if let Some(error) = unread(world, emitter, part) {
        return Err(error);
    }
    let place = world.place(emitter).ok_or_else(|| {
        "E0561: `emit` was given a thing with no `Transform`: an emitter lets its specks go from where it is".to_owned()
    })?;
    let fired = number(world, emitter, part, "fired") as i32;
    let made = world.spawn();
    let _ = world.insert(made, transform);
    let _ = world.insert(made, burst);
    let fields: Vec<(String, Value)> = ["x", "y", "z", "qx", "qy", "qz", "qw"]
        .iter()
        .zip([
            place.at[0],
            place.at[1],
            place.at[2],
            place.turn[0],
            place.turn[1],
            place.turn[2],
            place.turn[3],
        ])
        .filter(|(name, _)| world.field(transform, name).is_some())
        .map(|(name, value)| ((*name).to_owned(), Value::F32(value as f32)))
        .collect();
    for (name, value) in fields {
        let _ = world.set(made, transform, &name, value);
    }
    let copied: Vec<(&str, Value)> = LOOK
        .iter()
        .map(|(name, _)| *name)
        .chain(["color", "color_end", "layer", "seed", "model"])
        .chain(MOVES)
        .chain(MATERIAL.map(|(name, _)| name))
        .chain(WORDS)
        .chain(SHEET)
        .chain(FACING)
        .filter_map(|name| world.get(emitter, part, name).ok().map(|value| (name, value)))
        .collect();
    for (name, value) in copied {
        let _ = world.set(made, burst, name, value);
    }
    // A burst is under nothing: it is for whom its emitter is.
    world.same_for(emitter, made);
    let _ = world.set(made, burst, "first", Value::I32(fired));
    let _ = world.set(made, burst, "count", Value::I32(count as i32));
    let _ = world.set(emitter, part, "fired", Value::I32(fired.wrapping_add(count as i32)));
    Ok(made)
}

/// One step of `seconds`: every emitter with a `rate` lets go what it owes, in the order
/// of their slots and only as many as there is room for ([`MOST_SPECKS`]); then every
/// burst is aged, in the order of their slots, and each whose specks' life is over is
/// taken away. A refusal is an emitter's that [`emit`] would give.
pub fn age(world: &mut World, seconds: f32) -> Result<(), String> {
    if let (Some(part), Some(burst)) = (world.component(EMITTER), world.component(BURST)) {
        let mut flowing: Vec<Entity> =
            world.entities(part).filter(|emitter| number(world, *emitter, part, "rate") > 0.0).collect();
        flowing.sort_unstable_by_key(|entity| entity.index());
        let mut room = MOST_SPECKS - alive(world, burst);
        for emitter in flowing {
            let rate = number(world, emitter, part, "rate") as f32;
            let owed = number(world, emitter, part, "owed") as f32 + rate * seconds;
            let whole = owed.floor();
            let _ = world.set(emitter, part, "owed", Value::F32(owed - whole));
            let count = (f64::from(whole) as i64).min(room);
            if count >= 1 {
                emit(world, emitter, count as f64)?;
                room -= count;
            }
        }
    }
    let Some(burst) = world.component(BURST).filter(|burst| world.len(*burst) > 0) else { return Ok(()) };
    let mut made: Vec<Entity> = world.entities(burst).collect();
    made.sort_unstable_by_key(|entity| entity.index());
    for entity in made {
        let time = number(world, entity, burst, "time") as f32 + seconds;
        if f64::from(time) >= number(world, entity, burst, "life") {
            let _ = world.despawn(entity);
        } else {
            let _ = world.set(entity, burst, "time", Value::F32(time));
        }
    }
    Ok(())
}

/// How a 3D speck faces (`Emitter.face`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Face {
    /// The eye, turned by its own turn: a puff, a glow.
    #[default]
    Eye,
    /// Along the way it flies, from where it was `stretch` seconds before to where it is,
    /// across the eye's line: a spark, an ember.
    Velocity,
    /// Lying flat on what is under it, turned by its own turn about up: a mark, a ring.
    Ground,
}

impl Face {
    /// The face a word names: empty is the eye. None for another word.
    pub fn read(word: &str) -> Option<Self> {
        match word {
            "" | "eye" => Some(Self::Eye),
            "velocity" => Some(Self::Velocity),
            "ground" => Some(Self::Ground),
            _ => None,
        }
    }
}

/// One speck as it is drawn: where (x, y, z), how big, its colour (red, green, blue, 0 to
/// 255), how much of it is left, how much it adds, its layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speck {
    /// The burst it is one of: what draws it takes the burst's opacity and tint, and its
    /// picture.
    pub burst: Entity,
    /// Where it is: x, y and, in 3D, z.
    pub at: [f32; 3],
    /// Its width and height, in world units.
    pub size: f32,
    /// Its colour now: red, green, blue.
    pub color: [u8; 3],
    /// How much of it is left now, 0 to 1: 1 at its start, less by its `fade` at its end,
    /// or as its `alphas` say.
    pub opacity: f32,
    /// How much it adds to what is behind it rather than covering it, 0 to 1.
    pub add: f32,
    /// Its layer, in 2D.
    pub layer: i32,
    /// In 3D, how round and soft it is, 0 to 1: 0 a square, above 0 round, its edge faded
    /// over that much of the way in from its rim.
    pub soft: f32,
    /// In 3D, how many units before a surface behind it it fades out over, so it meets
    /// the surface with no line: 0 none.
    pub depth_fade: f32,
    /// In 2D, its turn now, in radians anticlockwise: its `turn` at its start and its
    /// `spin` since.
    pub turn: f32,
    /// How it faces.
    pub face: Face,
    /// With [`Face::Velocity`], where it was `stretch` seconds before (or when it was let
    /// go, if that is sooner): its tail. Where it is, for another face.
    pub from: [f32; 3],
    /// Seconds since it was let go: which frame of a clip it shows.
    pub age: f32,
    /// Its trail: where in [`Specks::trails`] its [`TRAIL_POINTS`] points start, oldest
    /// first and its own place the last. `None` without one.
    pub trail: Option<u32>,
    /// In 3D, its light times this: above 1 it is brighter than white, and glows in the
    /// bloom.
    pub glow: f32,
    /// In 3D, how much of it shows the light that reaches it, 0 to 1, in place of its own.
    pub lit: f32,
    /// In 3D, how much the hot core of its effect sheet (green) whitens it.
    pub core: f32,
    /// In 3D, how dark the halo of its effect sheet (alpha) lays under it, 0 to 1: what
    /// makes a pale shape read on pale ground.
    pub shade: f32,
    /// In 3D, how much of it is eaten now along its effect sheet's dissolve map (blue), 0
    /// to 1, from `erode` at its start to `erode_end` at its end; None when its emitter sets
    /// none of `core`, `shade`, `erode` and `erode_end`, and its picture is read as colour.
    pub erode: Option<f32>,
    /// The cell of its picture's sheet its life has come to (`cells_across` by
    /// `cells_down`, each shown for an even share of it, left to right and then down), as
    /// a part of the picture: left, top, width and height, from 0 to 1. The whole picture,
    /// `[0, 0, 1, 1]`, for a sheet of one.
    pub sheet: [f32; 4],
}

/// Every speck alive in a world, and their trails' points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Specks {
    /// The specks, burst by burst in the order of their slots.
    pub list: Vec<Speck>,
    /// The points of every trail, [`TRAIL_POINTS`] a speck that has one.
    pub trails: Vec<[f32; 3]>,
    /// Room kept for [`Specks::fill`]: the bursts by slot, with their rows.
    bursts: Vec<(Entity, usize)>,
    /// Room kept for [`Specks::fill`]: a burst's `sizes`, `colors`, `alphas` and `speeds`.
    curves: [Vec<f64>; 4],
}

impl IntoIterator for Specks {
    type Item = Speck;
    type IntoIter = std::vec::IntoIter<Speck>;
    fn into_iter(self) -> Self::IntoIter {
        self.list.into_iter()
    }
}

/// The cell of a sheet `across` by `down` that `share` of a life has come to, as a part of
/// the picture: left, top, width, height.
fn sheet_of(across: f64, down: f64, share: f64) -> [f32; 4] {
    let (across, down) = (across.max(1.0), down.max(1.0));
    let cell = libm::floor(share * across * down).min(across * down - 1.0);
    [cell % across / across, libm::floor(cell / across) / down, 1.0 / across, 1.0 / down].map(|n| n as f32)
}

/// What every speck of `burst` shows now, the same for them all: its age, in seconds, and
/// the cell of its sheet ([`Speck::sheet`]). None for a thing that is no burst.
pub fn burst_sheet(world: &World, burst: Entity) -> Option<(f32, [f32; 4])> {
    let part = world.component(BURST).filter(|part| world.has(burst, *part))?;
    let read = |field: &str| number(world, burst, part, field);
    let (time, life) = (read("time"), read("life").max(1e-6));
    Some((time as f32, sheet_of(read("cells_across"), read("cells_down"), (time / life).clamp(0.0, 1.0))))
}

/// A number from 0 to 1 from a seed and a speck's number, the same everywhere.
fn hashed(seed: u64, n: u64, salt: u64) -> f64 {
    let mut z = seed ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ salt.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// Every speck alive in `world`, burst by burst in the order of their slots: what the
/// renderer draws. `three` is whether the game is 3D, where a speck flies within `spread`
/// of its thing's up in every way round it; in 2D within `spread` either side of up.
pub fn specks(world: &World, three: bool) -> Specks {
    let mut out = Specks::default();
    out.fill(world, three);
    out
}

/// A float column of every burst, by its field's name: empty for none.
fn floats<'a>(world: &'a World, burst: crate::ComponentId, field: &str) -> crate::Rows<'a, f32> {
    world.column_f32(burst, field).unwrap_or_default()
}

/// Row `row` of a text column: empty for none.
fn text_at(column: &[String], row: usize) -> &str {
    column.get(row).map_or("", String::as_str)
}

impl Specks {
    /// Becomes every speck alive in `world`, as [`specks`] makes them, in the room these
    /// had: what a renderer calls each frame, so that once the room is there a frame of
    /// specks asks for no memory. Each column of the bursts is found once a call, not once
    /// a burst, and a curve is read into room kept here.
    pub fn fill(&mut self, world: &World, three: bool) {
        self.list.clear();
        self.trails.clear();
        let Some(burst) = world.component(BURST).filter(|burst| world.len(*burst) > 0) else { return };
        let mut made = std::mem::take(&mut self.bursts);
        made.clear();
        made.extend(world.entities(burst).enumerate().map(|(row, entity)| (entity, row)));
        made.sort_unstable_by_key(|(entity, _)| entity.index());
        let float = |field: &str| floats(world, burst, field);
        let whole = |field: &str| world.column_i32(burst, field).unwrap_or_default();
        let words = |field: &str| world.column_str(burst, field).unwrap_or(&[]);
        let [time, life, size, size_end, fade, speed, spread, gravity] =
            ["time", "life", "size", "size_end", "fade", "speed", "spread", "gravity"].map(float);
        let [drag, radial, vortex, turn, spin, trail, w, h] =
            ["drag", "radial", "vortex", "turn", "spin", "trail", "w", "h"].map(float);
        let [add, soft, depth_fade] = ["add", "soft", "depth_fade"].map(float);
        let [glow, core, shade, erode, erode_end, lit] = MATERIAL.map(|(name, _)| float(name));
        let [colors_from, colors_to, layers, seeds, firsts, counts, across, down] =
            ["color", "color_end", "layer", "seed", "first", "count", "cells_across", "cells_down"]
                .map(whole);
        let [shapes, sizes, colors, alphas, speeds, faces] =
            ["shape", "sizes", "colors", "alphas", "speeds", "face"].map(words);
        let stretch = float("stretch");
        let mut curves = std::mem::take(&mut self.curves);
        for &(entity, row) in &made {
            let Some(place) = world.place(entity) else { continue };
            let f = |column: crate::Rows<'_, f32>| column.get(row).map_or(0.0, f64::from);
            let i = |column: crate::Rows<'_, i32>| column.get(row).map_or(0.0, f64::from);
            for (keys, (column, colour)) in
                curves.iter_mut().zip([(sizes, false), (colors, true), (alphas, false), (speeds, false)])
            {
                if flight::keys_into(text_at(column, row), colour, keys).is_err() {
                    keys.clear();
                }
            }
            let [sizes, colors, alphas, speeds] = &curves;
            let (time, life) = (f(time), f(life).max(1e-6));
            let share = (time / life).clamp(0.0, 1.0);
            let (seed, first, count) = (i(seeds) as i64 as u64, i(firsts) as i64, i(counts) as i64);
            let colour = |column: crate::Rows<'_, i32>| {
                let hex = i(column) as i64 as u32;
                [16, 8, 0].map(|shift| f64::from((hex >> shift) & 0xff))
            };
            let color = match colors.is_empty() {
                true => {
                    let (from, to) = (colour(colors_from), colour(colors_to));
                    [0, 1, 2].map(|c| from[c] + (to[c] - from[c]) * share)
                }
                false => flight::colour_along(colors, share),
            };
            let color = color.map(|c| c.round().clamp(0.0, 255.0) as u8);
            let size = match sizes.is_empty() {
                true => (f(size) + (f(size_end) - f(size)) * share) as f32,
                false => flight::along(sizes, share) as f32,
            };
            let opacity = match alphas.is_empty() {
                true => (1.0 - f(fade).clamp(0.0, 1.0) * share) as f32,
                false => flight::along(alphas, share).clamp(0.0, 1.0) as f32,
            };
            let look = Look {
                place,
                three,
                life,
                time,
                seed,
                speed: f(speed),
                spread: f(spread),
                gravity: f(gravity),
                drag: f(drag).max(0.0),
                radial: f(radial),
                vortex: f(vortex).to_radians(),
                turn: f(turn),
                spin: f(spin),
                trail: f(trail).max(0.0),
                shape: flight::Shape::read(text_at(shapes, row)).unwrap_or(flight::Shape::Point),
                extent: (f(w).max(0.0), f(h).max(0.0)),
                speeds,
                stretch: f(stretch).max(0.0),
            };
            let face = Face::read(text_at(faces, row)).unwrap_or_default();
            let speck = Speck {
                burst: entity,
                at: [0.0; 3],
                size,
                color,
                opacity,
                add: f(add) as f32,
                layer: i(layers) as i32,
                soft: f(soft) as f32,
                depth_fade: f(depth_fade) as f32,
                glow: f(glow).max(0.0) as f32,
                lit: f(lit).clamp(0.0, 1.0) as f32,
                core: f(core).max(0.0) as f32,
                shade: f(shade).clamp(0.0, 1.0) as f32,
                erode: [core, shade, erode, erode_end].iter().any(|column| f(*column) != 0.0).then(|| {
                    let (from, to) = (f(erode), f(erode_end));
                    (from + (to - from) * share).clamp(0.0, 1.0) as f32
                }),
                turn: 0.0,
                face,
                from: [0.0; 3],
                age: time as f32,
                trail: None,
                sheet: sheet_of(i(across), i(down), share),
            };
            for n in first..first + count {
                look.fly_one(n as u64, speck, self);
            }
        }
        self.curves = curves;
        self.bursts = made;
    }
}

/// What every speck of one burst shares, as [`Specks::fill`] read it.
struct Look<'a> {
    place: crate::Place,
    three: bool,
    life: f64,
    time: f64,
    seed: u64,
    speed: f64,
    spread: f64,
    gravity: f64,
    drag: f64,
    radial: f64,
    vortex: f64,
    turn: f64,
    spin: f64,
    trail: f64,
    shape: flight::Shape,
    extent: (f64, f64),
    speeds: &'a [f64],
    stretch: f64,
}

impl Look<'_> {
    /// Speck number `n` of the burst, `speck` with its place, turn and trail worked out,
    /// put at the end of `out`.
    fn fly_one(&self, n: u64, speck: Speck, out: &mut Specks) {
        let Self { place, three, life, time, seed, speed, spread, gravity, .. } = *self;
        let (drag, radial, vortex, speeds) = (self.drag, self.radial, self.vortex, self.speeds);
        let (a, b, c) = (hashed(seed, n, 1), hashed(seed, n, 2), hashed(seed, n, 3));
        let fast = speed * (0.5 + 0.5 * c);
        let (start, out_at) = self.shape.start(self.extent, (hashed(seed, n, 4), hashed(seed, n, 5)), three);
        let turn: Quat = place.turn;
        let way = match (three, out_at) {
            (true, None) => {
                let (tilt, round) = ((spread * a).to_radians(), (360.0 * b).to_radians());
                let local =
                    [libm::sin(tilt) * libm::cos(round), libm::cos(tilt), libm::sin(tilt) * libm::sin(round)];
                quat::rotate(turn, local)
            }
            (false, None) => {
                let tilt = (spread * (2.0 * a - 1.0)).to_radians();
                [libm::sin(tilt), libm::cos(tilt), 0.0]
            }
            // Out from the middle, within `spread` of that all round it.
            (true, Some(angle)) => {
                let (tilt, round) = ((spread * a).to_radians(), (360.0 * b).to_radians());
                let (out, side) =
                    ([libm::cos(angle), 0.0, libm::sin(angle)], [-libm::sin(angle), 0.0, libm::cos(angle)]);
                let local = [0, 1, 2].map(|i| {
                    let across = [0.0, 1.0, 0.0][i] * libm::cos(round) + side[i] * libm::sin(round);
                    out[i] * libm::cos(tilt) + across * libm::sin(tilt)
                });
                quat::rotate(turn, local)
            }
            (false, Some(angle)) => {
                let angle = angle + (spread * (2.0 * a - 1.0)).to_radians();
                [libm::cos(angle), libm::sin(angle), 0.0]
            }
        };
        let start =
            if three && self.shape != flight::Shape::Point { quat::rotate(turn, start) } else { start };
        // Out from the emitter's place: from where it set off, or the way it went.
        let long = libm::sqrt(start.iter().map(|x| x * x).sum());
        let outward = if long > 1e-9 { start.map(|x| x / long) } else { way };
        let up = if vortex != 0.0 && three { quat::rotate(turn, [0.0, 1.0, 0.0]) } else { [0.0, 0.0, 1.0] };
        let fly = |time: f64| {
            let gone = flight::launched(speeds, life, drag, time);
            let pushed = if radial != 0.0 { radial * flight::pushed(drag, time) } else { 0.0 };
            let fall =
                if drag > 0.0 { gravity * flight::pushed(drag, time) } else { gravity * time * time / 2.0 };
            let mut at = [0, 1, 2].map(|axis| {
                let at = place.at[axis] + start[axis] + way[axis] * fast * gone;
                if radial != 0.0 {
                    at + outward[axis] * pushed
                } else {
                    at
                }
            });
            if vortex != 0.0 {
                let from = [0, 1, 2].map(|axis| at[axis] - place.at[axis]);
                let turned = flight::turn_about(from, up, vortex * time);
                at = [0, 1, 2].map(|i| place.at[i] + turned[i]);
            }
            [0, 1, 2].map(|axis| (at[axis] + if axis == 1 { fall } else { 0.0 }) as f32)
        };
        let spun = if self.turn != 0.0 || self.spin != 0.0 {
            let way = if hashed(seed, n, 8) < 0.5 { -1.0 } else { 1.0 };
            let rate = self.spin * (0.5 + 0.5 * hashed(seed, n, 7)) * way;
            (self.turn * hashed(seed, n, 6) + rate * time).to_radians() as f32
        } else {
            0.0
        };
        let trail = self.trail;
        let trailed = (trail > 0.0).then(|| {
            let at = out.trails.len() as u32;
            let since = (time - trail).max(0.0);
            let last = (TRAIL_POINTS - 1) as f64;
            let place = |k: usize| {
                if k == TRAIL_POINTS - 1 {
                    time
                } else {
                    since + (time - since) * k as f64 / last
                }
            };
            out.trails.extend((0..TRAIL_POINTS).map(|k| fly(place(k))));
            at
        });
        let at = fly(time);
        let from = if speck.face == Face::Velocity { fly((time - self.stretch).max(0.0)) } else { at };
        out.list.push(Speck { at, from, turn: spun, trail: trailed, ..speck });
    }
}
