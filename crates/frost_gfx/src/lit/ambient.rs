//! Twin of shaders/ambient.wgsl; SH and octahedral sampling live in SkyData.
pub(super) fn env_brdf(base: [f32; 3], metal: f32, rough: f32, facing: f32) -> [f32; 3] {
    let v = 1.0 - facing.clamp(0.0, 1.0);
    let grazing = v * v * v * v * v * (1.0 - rough) * (1.0 - rough);
    [0, 1, 2].map(|c| {
        let f0 = 0.04 * (1.0 - metal) + base[c] * metal;
        f0 * (1.0 - 0.28 * rough) + (1.0 - f0) * grazing
    })
}

use super::linear;
// `shaders/ambient.wgsl`'s sky_seen: mix the gradient in sRGB, then decode it. The mesh
// shader reflects neither the sky pass's sun disc/halo nor its haze below the horizon.
pub(super) fn sky_seen(sky: &crate::SkyView, dir: [f32; 3]) -> [f32; 3] {
    let low = 1.0 - dir[1].clamp(0.0, 1.0);
    let above = 1.0 - low * low * low;
    let under = (-dir[1] * 12.0).clamp(0.0, 1.0);
    [0, 1, 2].map(|c| {
        let color = if dir[1] < 0.0 {
            sky.horizon[c] * (1.0 - under) + sky.ground[c] * under
        } else {
            sky.horizon[c] * (1.0 - above) + sky.zenith[c] * above
        };
        linear(color)
    })
}
