//! Cheap live parameters: weather, light direction and the eye-adapted night response.
use super::{
    night,
    params::Params,
    tables::{self, Tables, R},
};
use frost_gfx::SkyData;
pub(super) fn update(data: &mut SkyData, p: &Params, t: &Tables, eye: [f32; 3], step: u32) {
    weather(data, p, eye, step);
    let sun = crate::sky::day(p.time, p.turn).towards;
    let moon = night::moon(p);
    let at = [0.0, R + p.altitude / 1000.0, 0.0];
    let sunlight = t.sun(at, sun);
    let phase = (1.0 - tables::dot(moon, sun)) * 0.5;
    let dark = ((-sun[1] - 0.015) / 0.14).clamp(0.0, 1.0);
    let dark = dark * dark * (3.0 - 2.0 * dark);
    let moon_tr = t.sun(at, moon);
    data.sun = sun.map(|v| v as f32);
    data.moon = moon.map(|v| v as f32);
    // Smooth, history-free eye response: the same saved step has the same night.
    data.moon_color = [0, 1, 2].map(|c| {
        (moon_tr[c] * [0.16, 0.24, 0.40][c] * phase * p.tint[c] * (0.2 + 0.8 * dark) * p.night) as f32
    });
    let cloudlight = t.sun([0.0, R + p.height[0] / 1000.0, 0.0], sun);
    let cloudlight = [0, 1, 2].map(|c| cloudlight[c] * p.tint[c]);
    let sunlight = [0, 1, 2].map(|c| sunlight[c] * p.tint[c]);
    let ambient = t.radiance(at, [0.0, 1.0, 0.0], sun);
    data.weather[0] = [dark as f32, p.turbidity as f32, p.albedo as f32, weather_kind(p)];
    // Its last: how bright the night sky's own light is (`Sky.night_light`).
    data.weather[5] = [cloudlight[0] as f32, cloudlight[1] as f32, cloudlight[2] as f32, p.night as f32];
    data.weather[6] =
        std::array::from_fn(|c| if c < 3 { (ambient[c] * 0.75 * p.tint[c]) as f32 } else { 0.0 });
    data.weather[7] = [sunlight[0] as f32, sunlight[1] as f32, sunlight[2] as f32, phase as f32];
    // The same adapted sky lights clouds, diffuse SH and reflections. Keeping the
    // response in radiance avoids a second exposure applied only to the background.
    let fill = data.night_sky([0.0, 1.0, 0.0]);
    for (c, value) in fill.iter().enumerate() {
        data.weather[6][c] += value;
    }
    shade_air(data);
}

/// Per-frame movement and weather contain no optical integration.
pub(super) fn weather(data: &mut SkyData, p: &Params, eye: [f32; 3], step: u32) {
    data.distance = (p.distance - p.haze_start).max(1.0);
    data.haze_start = p.haze_start;
    data.weather[1] = [p.coverage[0] as f32, p.density[0] as f32, p.height[0] as f32, p.tint[0] as f32];
    data.weather[2] = [p.coverage[1] as f32, p.density[1] as f32, p.height[1] as f32, p.tint[1] as f32];
    data.weather[3] = [
        (p.wind[0] * f64::from(step) / 60.0) as f32,
        (p.wind[1] * f64::from(step) / 60.0) as f32,
        step as f32,
        p.tint[2] as f32,
    ];
    data.weather[4] = [eye[0], eye[1], eye[2], 0.0];
    shade_air(data);
}

/// How much of the clear air's light the clouds leave it round the eye, in
/// `weather[4][3]`: the cloud shadow's mean over nine points 800 m apart about the eye,
/// once a frame, which the fog dims the air's light by (`sky_fog`).
fn shade_air(data: &mut SkyData) {
    let [x, _, z, _] = data.weather[4];
    let mut sum = 0.0;
    for (i, j) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j))) {
        sum += data.cloud_shadow([x + i as f32 * 800.0, 0.0, z + j as f32 * 800.0]);
    }
    data.weather[4][3] = sum / 9.0;
}

/// `weather[0][3]`: 0 a pictured sky (no weather), 1 weather, 2 weather whose low clouds
/// are of the soft form.
fn weather_kind(p: &Params) -> f32 {
    match (p.picture.is_empty(), p.soft) {
        (false, _) => 0.0,
        (true, false) => 1.0,
        (true, true) => 2.0,
    }
}
