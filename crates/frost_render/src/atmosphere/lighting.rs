//! Sky quadrature: diffuse SH and deterministic GGX-prefiltered octahedral radiance.
use super::tables::unit;
use frost_core::math::{cos, sin, sqrt};
use frost_gfx::{sky_basis, SkyData};
const PI: f64 = std::f64::consts::PI;
pub(super) fn sphere_direction(i: u32, n: u32) -> [f64; 3] {
    let y = 1.0 - 2.0 * (f64::from(i) + 0.5) / f64::from(n);
    let r = sqrt((1.0 - y * y).max(0.0));
    let a = f64::from(i) * 2.399963229728653;
    [r * cos(a), y, r * sin(a)]
}
pub(super) fn direction(uv: [f64; 2]) -> [f64; 3] {
    let mut x = uv[0] * 2.0 - 1.0;
    let mut z = uv[1] * 2.0 - 1.0;
    let y = 1.0 - x.abs() - z.abs();
    if y < 0.0 {
        let old = x;
        x = (1.0 - z.abs()) * if x < 0.0 { -1.0 } else { 1.0 };
        z = (1.0 - old.abs()) * if z < 0.0 { -1.0 } else { 1.0 };
    }
    unit([x, y, z])
}
/// Inverse of sky_data's horizon-concentrated sky_view_uv.
pub(super) fn view_direction(uv: [f64; 2]) -> [f64; 3] {
    let d = direction(uv);
    let flat = sqrt(d[0] * d[0] + d[2] * d[2]);
    if flat < 0.000001 {
        return d;
    }
    unit([d[0], d[1] * d[1] / flat * if d[1] < 0.0 { -1.0 } else { 1.0 }, d[2]])
}
pub(super) fn write(data: &mut SkyData, rect: [u32; 4], x: u32, y: u32, rgb: [f64; 3]) {
    let wide = data.size()[0];
    data.texels_mut()[((rect[1] + y) * wide + rect[0] + x) as usize] =
        [rgb[0] as f32, rgb[1] as f32, rgb[2] as f32, 1.0];
}
#[cfg(test)]
pub(super) fn derive(data: &mut SkyData) {
    diffuse(data);
    for row in 0..192 {
        reflection_row(data, row);
    }
}
pub(super) fn environment(data: &SkyData, d: [f32; 3]) -> [f32; 3] {
    data.sample([0, 64, 64, 64], frost_gfx::sky_uv(d))
}
/// How much of the day's last light, or its first, is about with the sun this high: whole
/// just under the horizon, none 17 degrees down or 14 up.
pub(super) fn dusk(sun: f32) -> f32 {
    let smooth = |a: f32, b: f32| {
        let t = ((sun - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    smooth(-0.30, -0.04) * (1.0 - smooth(0.0, 0.25))
}
pub(super) fn diffuse(data: &mut SkyData) {
    // Adapt diffuse illumination through civil twilight without flooding the visible
    // sky with a flat orange fill. Store the response in SH once: the shader and CPU
    // witness read the same coefficients, including during environment transitions.
    // A painted sky retains its authored radiance and the constant-sky identity; a closed
    // one is as bright as its light is, dusk's share in it already.
    let response =
        if data.weather[0][3] > 0.5 { 1.0 + 2.0 * dusk(data.sun[1]) * (1.0 - data.closed) } else { 1.0 };

    let mut sh = [[0.0f64; 3]; 9];
    for i in 0..2048 {
        let d = sphere_direction(i, 2048).map(|v| v as f32);
        let rgb = environment(data, d);
        let b = sky_basis(d);
        for j in 0..9 {
            for c in 0..3 {
                sh[j][c] += f64::from(rgb[c]) * f64::from(b[j]) * 4.0 * PI / 2048.0;
            }
        }
    }
    for (j, term) in sh.iter().enumerate() {
        let convolution = if j == 0 {
            1.0
        } else if j < 4 {
            2.0 / 3.0
        } else {
            0.25
        };
        data.sh[j] = term.map(|c| (c * convolution * f64::from(response)) as f32);
    }
}
#[cfg(test)]
pub(super) fn reflection_row(data: &mut SkyData, row: u32) {
    super::reflection::rows(data, row..row + 1);
}
