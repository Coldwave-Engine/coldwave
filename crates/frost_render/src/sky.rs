//! The sky and the time of day: what a 3D world's `Sky = { time, turn }` makes of the
//! sun, the light that is everywhere, and the colours a frame graph's `sky` pass draws
//! (`frost_gfx/src/sky.wgsl`). Worked out on the CPU in `f64` with `frost_core`'s turns (libm),
//! so the numbers are the same bits on every machine and in the browser; nothing here is
//! in the world or its checksum but the Sky's fields.

use frost_core::{quat, Schema, Value};

/// The `Sky` part: its time and turn, and whether its sun casts shadows as a `Light` of
/// kind "sun" does (`shadows`, around `reach` units of what the camera looks at, which is
/// that light's `range`, in as many `cascades`): it is the sun in a world with a Sky, so it takes over that
/// light's switch; and its haze, from `haze` to `haze_far` units from the eye, where the
/// meshes fade into the horizon's colour (none while `haze_far` is not beyond `haze`);
/// and its ground fog, `fog` thick at y = 0 and about a third as thick each `fog_height` higher,
/// in the air past `haze` (none while `fog` is 0); and how many times as much of the physical
/// sky's air is between the eye and a thing as its metres hold (`air`, 1 as the world is);
/// and whether its grounds shade the land past the sun's shadow map (`land_shadow`).
/// Each left out of the checksum while it holds its default.
pub(crate) fn schema() -> Schema {
    Schema::new("Sky")
        .field("time", Value::F32(12.0))
        .field("turn", Value::F32(0.0))
        .field("shadows", Value::Bool(false))
        .field("reach", Value::F32(30.0))
        .field("haze", Value::F32(0.0))
        .field("haze_far", Value::F32(0.0))
        .added("shadows")
        .added("reach")
        .added("haze")
        .added("haze_far")
        .field("model", Value::Str(String::new()))
        .added("model")
        .field("look", Value::Str(String::new()))
        .added("look")
        .field("picture", Value::Str(String::new()))
        .added("picture")
        .field("turbidity", Value::F32(-1.0))
        .added("turbidity")
        .field("albedo", Value::F32(-1.0))
        .added("albedo")
        .color("tint", 0xffffff)
        .added("tint")
        .field("altitude", Value::F32(0.0))
        .added("altitude")
        .field("cloud_coverage", Value::F32(-1.0))
        .added("cloud_coverage")
        .field("cloud_density", Value::F32(-1.0))
        .added("cloud_density")
        .field("cloud_height", Value::F32(1800.0))
        .added("cloud_height")
        .field("cirrus_coverage", Value::F32(-1.0))
        .added("cirrus_coverage")
        .field("cirrus_density", Value::F32(0.3))
        .added("cirrus_density")
        .field("cirrus_height", Value::F32(8000.0))
        .added("cirrus_height")
        .field("wind_x", Value::F32(8.0))
        .added("wind_x")
        .field("wind_z", Value::F32(2.0))
        .added("wind_z")
        .field("seed", Value::I32(1))
        .added("seed")
        .field("moon_phase", Value::F32(0.5))
        .added("moon_phase")
        .field("night_light", Value::F32(1.0))
        .added("night_light")
        .field("cascades", Value::I32(1))
        .added("cascades")
        .field("fog", Value::F32(0.0))
        .added("fog")
        .field("fog_height", Value::F32(50.0))
        .added("fog_height")
        .field("air", Value::F32(1.0))
        .added("air")
        .field("clouds", Value::Str(String::new()))
        .added("clouds")
        .words("clouds", &["", "soft"])
        .field("land_shadow", Value::Bool(false))
        .added("land_shadow")
}

/// The `Wind` part: the way it blows (`turn`, degrees about up, 0 toward -z, as a thing
/// turned so faces), how hard (`strength`, metres a second) and how gusty (`gusts`, 0 to
/// 1), which bends grass, sways a scatter's kinds by their `sway` and carries specks
/// (`frost_core::Wind`, one formula on the CPU and the device). Drawing alone.
pub(crate) fn wind_schema() -> Schema {
    Schema::new("Wind")
        .field("turn", Value::F32(0.0))
        .field("strength", Value::F32(3.0))
        .field("gusts", Value::F32(0.5))
}

/// The `Wind` that `eyes` see blow, or none.
pub fn wind(eyes: &frost_core::Eyes) -> frost_core::Wind {
    let world = eyes.world();
    let blows = |wind| Some((wind, world.row(eyes.one(wind)?, wind)?));
    let Some((wind, row)) = world.component("Wind").and_then(blows) else {
        return frost_core::Wind::default();
    };
    let field = |name: &str| world.column_f32(wind, name).map_or(0.0, |column| column.at(row));
    let finite = |n: f32| if n.is_finite() { n } else { 0.0 };
    frost_core::Wind::of(finite(field("turn")), finite(field("strength")), finite(field("gusts")))
}

/// How far the sun's path leans from straight up, in degrees, towards -z: at noon it
/// stands 50 degrees above the horizon.
const LEAN: f64 = 40.0;

/// What a sky at one time of day gives: the sun (or the moon) that lights the meshes, the
/// light from the sky that is everywhere, and the colours the sky is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Day {
    /// Towards the sun, one unit long.
    pub(crate) towards: [f64; 3],
    /// The way the light that lights the meshes shines: from the sun by day, from the
    /// moon (the other side) by night.
    pub(crate) shines: [f64; 3],
    /// That light's colour times its strength, in linear light.
    pub(crate) light: [f32; 3],
    /// The sky's light, everywhere, in linear light.
    pub(crate) ambient: [f32; 3],
    /// The colours straight up, at the horizon and straight down, as sRGB from 0 to 1.
    pub(crate) zenith: [f32; 3],
    pub(crate) horizon: [f32; 3],
    pub(crate) ground: [f32; 3],
    /// The sun's disc and halo, as sRGB from 0 to 1, times how strongly they show.
    pub(crate) glow: [f32; 3],
}

/// 0 below `from`, 1 above `to`, and the smooth step between: a polynomial.
fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * t)
}

/// A colour written `0xRRGGBB`, as sRGB from 0 to 1.
fn rgb(hex: u32) -> [f64; 3] {
    [16, 8, 0].map(|shift| f64::from((hex >> shift) & 0xff) / 255.0)
}

/// An sRGB colour from 0 to 1 in linear light, by the byte nearest it.
fn linear(colour: [f64; 3]) -> [f64; 3] {
    colour.map(|c| f64::from(frost_core::linear_of((c.clamp(0.0, 1.0) * 255.0).round() as u8)))
}

fn narrow(v: [f64; 3]) -> [f32; 3] {
    v.map(|n| n as f32)
}

/// How dark it is at `time` hours with the sun's path turned `turn`: 0 while the sun is
/// more than a little up, 1 once it is just under the horizon, smoothly between.
pub(crate) fn dark(time: f32, turn: f32) -> f32 {
    let h = day(time, turn).towards[1];
    (1.0 - smooth(-0.05, 0.10, h)) as f32
}

/// The sky at `time` hours (read modulo 24), its sun's path turned `turn` degrees about +y.
pub(crate) fn day(time: f32, turn: f32) -> Day {
    let hours = f64::from(time).rem_euclid(24.0);
    let hours = if hours.is_finite() { hours } else { 12.0 };
    // Risen along +x at six, highest at noon, set along -x at six in the evening.
    let path = quat::turn(f64::from(turn), -LEAN, (hours - 6.0) * 15.0);
    let towards = quat::rotate(path, [1.0, 0.0, 0.0]);
    let h = towards[1];
    let day = smooth(-0.10, 0.15, h);
    // Strongest with the sun on the horizon, gone by the time it is 17 degrees up or down.
    let dusk = 1.0 - smooth(0.0, 0.3, h.abs());
    let dusk = dusk * dusk;

    let zenith = mix(rgb(0x060a18), rgb(0x2f6fd0), day);
    let zenith = mix(zenith, rgb(0x46508a), dusk * 0.6);
    let horizon = mix(rgb(0x121a2c), rgb(0xb4d4f0), day);
    let horizon = mix(horizon, rgb(0xf0905a), dusk * 0.85);
    let ground = mix(rgb(0x07080b), rgb(0x5d5a52), day);
    let ground = mix(ground, rgb(0x3c3036), dusk * 0.5);

    // The sun's light: warm on the horizon, white high up; the moon's cool and dim.
    let warmth = smooth(0.0, 0.5, h);
    let sun = mix([1.0, 0.42, 0.16], [1.0, 0.95, 0.88], warmth);
    let strength = 0.9 * smooth(-0.02, 0.12, h);
    let moon = 0.10 * smooth(0.05, 0.25, -h);
    let (shines, light) = match strength >= moon {
        true => (towards.map(|n| -n), sun.map(|c| c * strength)),
        false => (towards, [0.45, 0.55, 0.85].map(|c| c * moon)),
    };
    let glow = sun.map(|c| c * smooth(-0.04, 0.04, h));
    let (up, side) = (linear(zenith), linear(horizon));
    let ambient = [0, 1, 2].map(|c| (up[c] * 0.6 + side[c] * 0.4) * 0.55);
    Day {
        towards,
        shines,
        light: narrow(light),
        ambient: narrow(ambient),
        zenith: narrow(zenith),
        horizon: narrow(horizon),
        ground: narrow(ground),
        glow: narrow(glow),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-9)
    }

    #[test]
    fn the_sun_rises_along_x_stands_fifty_degrees_up_at_noon_and_sets_along_minus_x() {
        assert!(near(day(6.0, 0.0).towards, [1.0, 0.0, 0.0]), "{:?}", day(6.0, 0.0).towards);
        let noon = day(12.0, 0.0).towards;
        let up = 50f64.to_radians();
        assert!(near(noon, [0.0, up.sin(), -up.cos()]), "{noon:?}");
        assert!(near(day(18.0, 0.0).towards, [-1.0, 0.0, 0.0]));
        assert!(day(0.0, 0.0).towards[1] < -0.6, "midnight is under the horizon");
        // Read modulo 24, and a turn turns the path about +y.
        assert_eq!(day(36.0, 0.0), day(12.0, 0.0));
        assert_eq!(day(-6.0, 0.0), day(18.0, 0.0));
        assert!(near(day(6.0, 90.0).towards, [0.0, 0.0, -1.0]), "{:?}", day(6.0, 90.0).towards);
    }

    #[test]
    fn the_light_is_white_and_strong_at_noon_warm_at_dusk_and_the_moon_s_at_night() {
        let noon = day(12.0, 0.0);
        assert!(noon.light[0] > 0.85 && noon.light[2] > 0.75, "{:?}", noon.light);
        assert!(near(noon.shines, noon.towards.map(|n| -n)), "the sun shines away from itself");
        let dusk = day(17.75, 0.0);
        assert!(dusk.light[0] > 0.0 && dusk.light[2] < dusk.light[0] * 0.5, "warm: {:?}", dusk.light);
        assert!(dusk.horizon[0] > dusk.horizon[2], "a red horizon: {:?}", dusk.horizon);
        let night = day(0.0, 0.0);
        assert!(near(night.shines, night.towards), "the moon is on the sun's other side");
        assert!(night.light[2] > night.light[0] && night.light[2] < 0.1, "{:?}", night.light);
        assert!(night.zenith.iter().all(|c| *c < 0.1) && night.glow == [0.0; 3]);
        assert!(noon.ambient[2] > night.ambient[2] * 4.0);
    }

    #[test]
    fn the_device_s_wind_is_the_one_formula_and_the_lowest_wind_blows() {
        // `wind_at` in the view's shader, as `frost_core::Wind::at` works it out.
        use frost_core::wind::{GUST_FASTER, GUST_LONG, GUST_SHORT};
        let wgsl = include_str!("../../frost_gfx/src/shaders/view.wgsl");
        for line in [
            format!("let a1 = 6.283185307179586 / {GUST_LONG:.1} * (u - c * t);"),
            format!("let a2 = 6.283185307179586 / {GUST_SHORT:.1} * (0.8 * u + 0.6 * v - {GUST_FASTER:.1} * c * t);"),
            "let roll = 1.0 + 0.6 * sin(a1) + 0.4 * sin(a2);".to_owned(),
            "return w * (1.0 - view.wind.z + view.wind.z * roll);".to_owned(),
            "let c = max(strength, 1.0);".to_owned(),
        ] {
            assert!(wgsl.contains(&line), "view.wgsl has no `{line}`");
        }
        let wind = |world: &frost_core::World| super::wind(&world.eyes(frost_core::PlayerId(0)));
        let mut world = frost_core::World::new();
        assert_eq!(wind(&world), frost_core::Wind::default(), "no Wind, no wind");
        let id = world.declare(wind_schema()).unwrap();
        let (first, second) = (world.spawn(), world.spawn());
        for (entity, strength) in [(second, 9.0), (first, 4.0)] {
            world.insert(entity, id).unwrap();
            world.set(entity, id, "strength", frost_core::Value::F32(strength)).unwrap();
        }
        assert_eq!(wind(&world), frost_core::Wind::of(0.0, 4.0, 0.5));
    }
}
