//! Ribbons: a `Ribbon` on a thing leaves a strip behind it, through where the thing was
//! over the last `life` seconds: a blade's swing, a bolt's tail. With `to` naming another
//! thing the strip spans the two (a blade's grip and its tip, each a thing under a joint or
//! anywhere); with none it is `width` wide about the thing, across the eye's line.
//!
//! Where the thing was is not a formula, so it is kept, and kept in the world: each step
//! after the animation ([`ribbons`]) the two ends are written at the end of `points`, a text
//! of the component, with the ribbon's `time` then, and the ends older than `life` are let
//! go. So a moment put back, seeked to or played on another machine has the same strip, in
//! the checksum and a snapshot, and drawing it writes nothing. A ribbon turned off (`on`)
//! takes no new end and fades out as its ends age; turned on again it starts a strip of its
//! own, not one across the gap.

use crate::{Entity, Schema, Value, World};

/// The component's name.
pub const RIBBON: &str = "Ribbon";
/// The most ends a ribbon keeps: at 60 steps a second, a `life` of a second and a bit.
pub const RIBBON_POINTS: usize = 64;

/// The characters of one end in `points`: whether it starts a strip, then seven numbers
/// (the two ends' places and its time), each the eight hexadecimal digits of its bits.
const WIDE: usize = 1 + 7 * 8;

/// The `Ribbon` component: declared in a 3D game whose texts name it.
pub fn ribbon_schema() -> Schema {
    Schema::new(RIBBON)
        .entity("to", "")
        .field("on", Value::Bool(true))
        .field("life", Value::F32(0.3))
        .field("width", Value::F32(0.2))
        .field("taper", Value::F32(1.0))
        .color("color", 0xff_ffff)
        .color("color_end", 0xff_ffff)
        .field("fade", Value::F32(1.0))
        .field("add", Value::F32(1.0))
        .field("glow", Value::F32(1.0))
        .field("soft", Value::F32(0.0))
        .field("depth_fade", Value::F32(0.0))
        .field("image", Value::Str(String::new()))
        .field("time", Value::F32(0.0))
        .field("points", Value::Str(String::new()))
}

/// Where a ribbon's two ends were at one step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RibbonPoint {
    /// Where the thing was.
    pub from: [f32; 3],
    /// Where the thing `to` names was; the thing's own place with none.
    pub to: [f32; 3],
    /// The ribbon's `time` when it was there.
    pub born: f32,
    /// Whether a strip starts here: nothing is drawn between it and the end before.
    pub first: bool,
}

/// The value of a hexadecimal digit, by its byte: 16 for a byte that is none.
const DIGIT: [u8; 256] = {
    let mut table = [16u8; 256];
    let mut at = 0;
    while at < 16 {
        table[b"0123456789abcdef"[at] as usize] = at as u8;
        at += 1;
    }
    table
};

/// The number eight hexadecimal digits are the bits of; None where one is no digit.
fn number_of(digits: &[u8]) -> Option<f32> {
    let mut bits = 0u32;
    for digit in digits {
        let value = DIGIT[*digit as usize];
        if value > 15 {
            return None;
        }
        bits = bits << 4 | u32::from(value);
    }
    Some(f32::from_bits(bits))
}

/// The ends a ribbon's `points` holds, oldest first, into `out` (emptied first). A text
/// that is not such a text gives the ends up to where it stops being one.
pub fn ribbon_points(points: &str, out: &mut Vec<RibbonPoint>) {
    out.clear();
    for piece in points.as_bytes().as_chunks::<WIDE>().0 {
        let mut numbers = [0.0f32; 7];
        for (number, digits) in numbers.iter_mut().zip(piece[1..].as_chunks::<8>().0) {
            let Some(read) = number_of(digits) else { return };
            *number = read;
        }
        let [a, b, c, d, e, f, born] = numbers;
        out.push(RibbonPoint { from: [a, b, c], to: [d, e, f], born, first: piece[0] == b'|' });
    }
}

/// Writes `point` at the end of `text`, as [`ribbon_points`] reads it.
fn write(point: &RibbonPoint, text: &mut String) {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    text.push(if point.first { '|' } else { '.' });
    let [a, b, c] = point.from;
    let [d, e, f] = point.to;
    for number in [a, b, c, d, e, f, point.born] {
        let bits = crate::data::bits32(number);
        for shift in (0..8).rev() {
            text.push(DIGITS[(bits >> (shift * 4) & 0xf) as usize] as char);
        }
    }
}

fn number(world: &World, entity: Entity, part: crate::ComponentId, field: &str) -> f32 {
    match world.get(entity, part, field) {
        Ok(Value::F32(n)) => n,
        _ => 0.0,
    }
}

/// One step of `seconds` for every ribbon, in the order of their slots: its time goes on
/// while it is on or has ends, its ends older than `life` are let go (but the newest of
/// them, which the strip's tail lies before), and one that is on takes where its thing and
/// its `to` are now as its newest end. A ribbon off and empty is not written. Only the
/// ends let go and the one taken are read or written: the rest of the text is kept as it is.
pub fn ribbons(world: &mut World, seconds: f32) {
    let Some(part) = world.component(RIBBON).filter(|part| world.len(*part) > 0) else { return };
    let mut things: Vec<Entity> = world.entities(part).collect();
    things.sort_unstable_by_key(|entity| entity.index());
    for entity in things {
        let on = matches!(world.get(entity, part, "on"), Ok(Value::Bool(true)));
        let Ok(Value::Str(mut kept)) = world.get(entity, part, "points") else { continue };
        let before = number(world, entity, part, "time");
        // A text that is no ribbon's ends (a scene wrote it) is none.
        if !kept.is_ascii() || kept.len() % WIDE != 0 {
            kept.clear();
        }
        if !on && kept.is_empty() {
            if before != 0.0 {
                let _ = world.set(entity, part, "time", Value::F32(0.0));
            }
            continue;
        }
        let life = number(world, entity, part, "life").max(0.0);
        let time = before + seconds;
        let ends = on.then(|| world.place(entity)).flatten().map(|place| {
            let to = match world.get(entity, part, "to") {
                Ok(Value::Str(name)) if !name.is_empty() => world.named(&name).and_then(|to| world.place(to)),
                _ => None,
            };
            (place.at.map(|n| n as f32), to.map_or(place.at, |to| to.at).map(|n| n as f32))
        });
        let born = |text: &str, at: usize| {
            let end = (at + 1) * WIDE;
            number_of(&text.as_bytes()[end - 8..end]).unwrap_or(0.0)
        };
        if let Some((from, to)) = ends {
            // The end before was taken the step before, or a strip starts here.
            let first = kept.is_empty() || born(&kept, kept.len() / WIDE - 1).to_bits() != before.to_bits();
            write(&RibbonPoint { from, to, born: time, first }, &mut kept);
        }
        let count = kept.len() / WIDE;
        let old = |at: usize| time - born(&kept, at) >= life;
        let mut gone = 0;
        while gone < count {
            let over = match gone + 1 < count {
                true => old(gone + 1) || (old(gone) && kept.as_bytes()[(gone + 1) * WIDE] == b'|'),
                false => old(gone) && !on,
            };
            if !over && count - gone <= RIBBON_POINTS {
                break;
            }
            gone += 1;
        }
        kept.drain(..gone * WIDE);
        let empty = kept.is_empty();
        let _ = world.set(entity, part, "points", Value::Str(kept));
        let _ = world.set(entity, part, "time", Value::F32(if empty { 0.0 } else { time }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 3D world with a ribbon on a thing "blade" whose tip is the thing "tip".
    fn made() -> (World, Entity, Entity) {
        let mut world = World::new();
        world.declare(crate::Space::Three.transform()).unwrap();
        world.declare(ribbon_schema()).unwrap();
        let (transform, part) = (world.component("Transform").unwrap(), world.component(RIBBON).unwrap());
        let (blade, tip) = (world.spawn(), world.spawn());
        world.name(tip, "tip").unwrap();
        for thing in [blade, tip] {
            world.insert(thing, transform).unwrap();
        }
        world.insert(blade, part).unwrap();
        world.set(blade, part, "to", Value::Str("tip".to_owned())).unwrap();
        world.set(blade, part, "life", Value::F32(0.1)).unwrap();
        (world, blade, tip)
    }

    fn kept(world: &World, blade: Entity) -> Vec<RibbonPoint> {
        let part = world.component(RIBBON).unwrap();
        let Ok(Value::Str(text)) = world.get(blade, part, "points") else { panic!() };
        let mut points = Vec::new();
        ribbon_points(&text, &mut points);
        points
    }

    fn step(world: &mut World, tip: Entity, x: f32) {
        let transform = world.component("Transform").unwrap();
        world.set(tip, transform, "x", Value::F32(x)).unwrap();
        ribbons(world, 1.0 / 60.0);
    }

    #[test]
    fn a_ribbon_keeps_where_its_ends_were_for_its_life_and_one_end_past_it() {
        let (mut world, blade, tip) = made();
        for n in 0..20 {
            step(&mut world, tip, n as f32);
        }
        let points = kept(&world, blade);
        // A life of six steps: the ends younger than it, and the one the tail lies before.
        assert_eq!(points.len(), 7, "{points:?}");
        assert_eq!(points.last().unwrap().to, [19.0, 0.0, 0.0]);
        assert_eq!(points.last().unwrap().from, [0.0; 3]);
        assert!(points.iter().all(|point| !point.first), "one strip: {points:?}");
        // The same world gives the same text: a snapshot put back goes on as it did.
        let mut again = world.clone();
        step(&mut world, tip, 20.0);
        step(&mut again, tip, 20.0);
        assert_eq!(world.checksum(), again.checksum());
    }

    #[test]
    fn a_ribbon_turned_off_fades_out_and_one_turned_on_again_starts_its_own_strip() {
        let (mut world, blade, tip) = made();
        let part = world.component(RIBBON).unwrap();
        for n in 0..4 {
            step(&mut world, tip, n as f32);
        }
        world.set(blade, part, "on", Value::Bool(false)).unwrap();
        step(&mut world, tip, 4.0);
        step(&mut world, tip, 5.0);
        assert_eq!(kept(&world, blade).len(), 4, "no end is taken while it is off");
        world.set(blade, part, "on", Value::Bool(true)).unwrap();
        step(&mut world, tip, 6.0);
        let points = kept(&world, blade);
        assert!(points.last().unwrap().first, "a strip of its own: {points:?}");
        world.set(blade, part, "on", Value::Bool(false)).unwrap();
        for _ in 0..12 {
            ribbons(&mut world, 1.0 / 60.0);
        }
        assert!(kept(&world, blade).is_empty());
        assert_eq!(number(&world, blade, part, "time"), 0.0, "its clock starts again from nothing");
        let checksum = world.checksum();
        ribbons(&mut world, 1.0 / 60.0);
        assert_eq!(world.checksum(), checksum, "off and empty, it is not written");
    }

    #[test]
    fn a_ribbon_keeps_no_more_ends_than_its_most() {
        let (mut world, blade, tip) = made();
        let part = world.component(RIBBON).unwrap();
        world.set(blade, part, "life", Value::F32(10.0)).unwrap();
        for n in 0..100 {
            step(&mut world, tip, n as f32);
        }
        let points = kept(&world, blade);
        assert_eq!((points.len(), points[0].to[0]), (RIBBON_POINTS, 36.0));
    }
}
