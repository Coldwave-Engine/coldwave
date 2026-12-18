//! `Shake`: a 2D camera shaken by trauma. A script adds to `trauma` (0 to 1) when
//! something hits; it falls by `recover` a second, and while it lasts the picture is moved
//! off the camera's place by up to `most` units times trauma squared, a smooth noise `rate`
//! times a second picked by `seed`. So a big hit shakes hard and settles fast, small ones
//! barely, and the same run shakes the same way everywhere.
//!
//! The offset is world state, kept in the component (`x`, `y`) and in the checksum, and
//! only the picture is moved by it: the camera's `Transform` stays where it is, so what
//! follows a thing and a script that reads the camera are not thrown by the shake. Worked
//! in 64 bits with `libm`.

use crate::{Entity, Schema, Value, World};

/// The component's name.
pub const SHAKE: &str = "Shake";

/// The `Shake` component: declared in every game.
pub fn shake_schema() -> Schema {
    Schema::new(SHAKE)
        .field("trauma", Value::F32(0.0))
        .field("recover", Value::F32(1.0))
        .field("most", Value::F32(8.0))
        .field("rate", Value::F32(15.0))
        .field("seed", Value::I32(0))
        .field("time", Value::F32(0.0))
        .field("x", Value::F32(0.0))
        .field("y", Value::F32(0.0))
}

fn number(world: &World, entity: Entity, component: crate::ComponentId, field: &str) -> f64 {
    match world.get(entity, component, field) {
        Ok(Value::F32(n)) => f64::from(n),
        Ok(Value::I32(n)) => f64::from(n),
        _ => 0.0,
    }
}

/// A number from -1 to 1 for whole `n`, the same everywhere.
fn noise_at(seed: u64, n: i64, axis: u64) -> f64 {
    let mut z =
        seed ^ (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ axis.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}

/// Smooth noise from -1 to 1 at `t`: between whole numbers eased from one to the next.
fn noise(seed: u64, t: f64, axis: u64) -> f64 {
    let at = libm::floor(t);
    let past = t - at;
    let ease = past * past * (3.0 - 2.0 * past);
    let (from, to) = (noise_at(seed, at as i64, axis), noise_at(seed, at as i64 + 1, axis));
    from + (to - from) * ease
}

/// One step of `seconds` for every shaken thing, in the order of their slots: its time
/// goes on while there is trauma (and is 0 when there is none), its offset is worked out
/// for that time and trauma, and its trauma falls by `recover` a second. A field is
/// written only when it changes.
pub fn shake(world: &mut World, seconds: f32) {
    let Some(shake) = world.component(SHAKE).filter(|shake| world.len(*shake) > 0) else { return };
    let mut things: Vec<Entity> = world.entities(shake).collect();
    things.sort_unstable_by_key(|entity| entity.index());
    for entity in things {
        let read = |field: &str| number(world, entity, shake, field);
        let trauma = read("trauma").clamp(0.0, 1.0);
        let (rate, most, seed) = (read("rate"), read("most"), read("seed") as i64 as u64);
        let time = if trauma > 0.0 { read("time") + f64::from(seconds) } else { 0.0 };
        let strength = most * trauma * trauma;
        let offset = [1, 2].map(|axis| match strength == 0.0 {
            true => 0.0,
            false => (strength * noise(seed, time * rate, axis)) as f32,
        });
        let left = (trauma - read("recover").max(0.0) * f64::from(seconds)).max(0.0) as f32;
        let written = [("trauma", left), ("time", time as f32), ("x", offset[0]), ("y", offset[1])];
        let was = written.map(|(field, _)| read(field) as f32);
        for ((field, value), was) in written.into_iter().zip(was) {
            if was != value {
                let _ = world.set(entity, shake, field, Value::F32(value));
            }
        }
    }
}
