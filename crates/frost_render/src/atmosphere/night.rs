//! Seeded stellar catalogue, galactic band and a spherical moon lit by the sun.
//! Placement uses Sky.time; twinkle uses the saved simulation change tick, never a clock.
use super::{
    params::Params,
    tables::{dot, unit},
};
use frost_core::{
    math::{cos, pow, sin, sqrt},
    quat,
};
use frost_gfx::{sky_uv, SkyData};
const PI: f64 = std::f64::consts::PI;
pub(super) fn stellar_turn(time: f32) -> [f64; 4] {
    quat::turn(f64::from(time).rem_euclid(24.0) * 15.0, 25.0, 0.0)
}
pub(super) fn moon(p: &Params) -> [f64; 3] {
    // Phase is an orbital elongation: 0 new, .5 full. Inclination keeps eclipses rare.
    let path = quat::turn(f64::from(p.turn), -35.0, (f64::from(p.time) - 6.0) * 15.0 - p.phase * 360.0);
    unit(quat::rotate(path, [1.0, 0.0, 0.0]))
}
/// How much of the moon's face is lit: 0 new, 1 full.
pub(super) fn phase(moon: [f64; 3], sun: [f64; 3]) -> f64 {
    (1.0 - dot(moon, sun)) * 0.5
}
/// How far the night has come: 0 until the sun is a degree down, 1 from nine.
pub(super) fn dark(sun: [f64; 3]) -> f64 {
    let dark = ((-sun[1] - 0.015) / 0.14).clamp(0.0, 1.0);
    dark * dark * (3.0 - 2.0 * dark)
}
/// The light of a moon so lit on a night so dark, where `through` of it passes the air.
pub(super) fn light(p: &Params, through: [f64; 3], (phase, dark): (f64, f64), tint: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|c| through[c] * [0.16, 0.24, 0.40][c] * phase * tint[c] * (0.2 + 0.8 * dark) * p.night)
}
pub(super) fn stars(data: &mut SkyData, p: &Params, sun: [f64; 3], step: u32) {
    let wide = data.size()[0];
    let dark = 1.0;
    let _ = sun;
    if dark <= 0.0 {
        return;
    }
    data.stars = true;
    let mut rng = frost_core::Rng::new(p.seed);
    let turn = stellar_turn(p.time);
    for _ in 0..1800 {
        let y = 2.0 * f64::from(rng.next_f32()) - 1.0;
        let a = f64::from(rng.next_f32()) * 2.0 * PI;
        let r = sqrt((1.0 - y * y).max(0.0));
        let d = quat::rotate(turn, [r * cos(a), y, r * sin(a)]);
        let magnitude = 1.0 + 5.0 * f64::from(rng.next_f32());
        let warm = rng.next_f32() < 0.3;
        let phase = f64::from(rng.next_f32()) * 2.0 * PI;
        if d[1] <= 0.0 {
            continue;
        }
        let twinkle = 0.85 + 0.15 * sin(f64::from(step) * 0.17 + phase);
        let strength = pow(10.0, -0.4 * (magnitude - 1.0)) * dark * twinkle;
        let uv = sky_uv(d.map(|v| v as f32));
        let [x, y] = uv.map(|n| (n * 64.0).floor().clamp(0.0, 63.0) as u32);
        let texel = &mut data.texels_mut()[(y * wide + 416 + x) as usize];
        if strength as f32 > texel[3].abs() {
            *texel = [
                d[0] as f32,
                d[1] as f32,
                d[2] as f32,
                if warm { -strength as f32 } else { strength as f32 },
            ];
        }
    }
}
