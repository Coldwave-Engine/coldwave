//! The lit pass's light worked out on the CPU, one term at a time: the shader modules'
//! BRDF, light loop and shadows, line for line in `f32`, so a tool
//! can say how much of a pixel's light each light gives and why. The sum, written back as
//! sRGB, is the pixel the device draws within the lit bound (`frost_remote`'s
//! `tests/light.rs` holds the two together on a grid: a change to the WGSL that this does
//! not follow fails there).
//!
//! What it is given is the surface at the point as the fragment shader has it after its
//! pictures are read: the base colour in linear light, metal, roughness, occlusion and the
//! glow. The caller reads them; for a part with pictures it says which it could not.
//! The caller supplies the renderer's material overrides and inherited emission, opacity
//! and tint. Legacy gradient or physical SH and prefiltered sky light is evaluated here,
//! before glow, as the shader does. Double-sided lighting, unlit paint and added specks are not followed. The caller
//! lists unread pictures, material functions and the unseen destination of a transparent
//! surface in `drawn.unread`; its colour and shares are partial while that list is not empty.

use crate::batch::{View3, LIGHTS, MOST_LIGHTS, SHADOW_SIDE};
mod ambient;

/// `shaders/brdf.wgsl`'s `PI` (3.14159265), which is this in `f32`.
const PI: f32 = std::f32::consts::PI;

/// A lit surface at one point, as `mesh_fragment` has it before the light is added.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LitPoint {
    /// Where it is, in the world.
    pub at: [f32; 3],
    /// The corner's normal, one long: what the shadow map is looked up along.
    pub flat: [f32; 3],
    /// The normal it is lit with (the corner's, bent by a normal picture), one long.
    pub normal: [f32; 3],
    /// Its colour in linear light, after the material's `fragment`.
    pub base: [f32; 3],
    /// Metal, 0 to 1.
    pub metal: f32,
    /// Roughness, 0 to 1.
    pub rough: f32,
    /// How much of the light that is everywhere it gets: 1 less its occlusion.
    pub shade: f32,
    /// Its own light, in linear light: the glow picture times the glow's colour.
    pub glow: [f32; 3],
}

/// What each light gives the point, in linear light, before they are summed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Terms {
    /// The light that is everywhere: the view's `ambient`, times the share of it baked light
    /// says the point sees.
    pub ambient: [f32; 3],
    /// Baked light (`View3::baked`): what the scene gives back of the sun's, the lights' and
    /// the sky's light, and what glows; the sky's own share is `sky_light` and `ambient`.
    #[cfg(feature = "baked")]
    pub baked: [f32; 3],
    /// Directional diffuse sky light, cosine-convolved L2 spherical harmonics.
    pub sky_light: [f32; 3],
    /// The moon's weak directional contribution, including its phase.
    pub moon: [f32; 3],
    /// Fraction of sunlight transmitted by the projected cloud sheet.
    pub cloud_shadow: f32,
    /// Fraction of it that comes past the land between, far off (`Sky.land_shadow`).
    pub land_shadow: f32,
    /// The sun, as much of it as reaches the point.
    pub sun: [f32; 3],
    /// Each of the view's point and spot lights: its strongest in their order (those past
    /// `count` give 0), then from `LIGHTS` on each of [`View3::more`] in its order.
    pub lights: [[f32; 3]; MOST_LIGHTS],
    /// The sky mirrored by metal, before the glow is added.
    pub sky: [f32; 3],
    /// The surface's own glow.
    pub glow: [f32; 3],
}

impl Default for Terms {
    fn default() -> Self {
        Self {
            ambient: [0.0; 3],
            #[cfg(feature = "baked")]
            baked: [0.0; 3],
            sky_light: [0.0; 3],
            moon: [0.0; 3],
            cloud_shadow: 0.0,
            land_shadow: 0.0,
            sun: [0.0; 3],
            lights: [[0.0; 3]; MOST_LIGHTS],
            sky: [0.0; 3],
            glow: [0.0; 3],
        }
    }
}

impl Terms {
    /// Every term summed, in linear light, before it is cut to 1.
    pub fn sum(&self) -> [f32; 3] {
        let mut sum = self.ambient;
        #[cfg(feature = "baked")]
        if self.baked != [0.0; 3] {
            (0..3).for_each(|c| sum[c] += self.baked[c]);
        }
        if self.sky_light != [0.0; 3] {
            (0..3).for_each(|c| sum[c] += self.sky_light[c]);
        }
        for term in [self.sun].iter().chain(&self.lights) {
            (0..3).for_each(|c| sum[c] += term[c]);
        }
        if self.moon != [0.0; 3] {
            (0..3).for_each(|c| sum[c] += self.moon[c]);
        }
        // Keep the old sum's operations unchanged when no sky is reflected.
        if self.sky != [0.0; 3] {
            (0..3).for_each(|c| sum[c] += self.sky[c]);
        }
        (0..3).for_each(|c| sum[c] += self.glow[c]);
        sum
    }

    /// The pixel the sum is written as with no haze: each channel cut to 1 and encoded as
    /// sRGB, a byte ([`hazed_pixel`] with the haze).
    pub fn pixel(&self) -> [u8; 3] {
        self.sum().map(|c| (encoded(c.min(1.0)) * 255.0).round().clamp(0.0, 255.0) as u8)
    }
}

/// An sRGB channel from 0 to 1 in linear light: `shaders/color.wgsl`'s `linear`.
pub fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// A channel in linear light encoded as sRGB from 0 to 1: `shaders/color.wgsl`'s `encoded`.
pub fn encoded(c: f32) -> f32 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// A normal turned by the 3 by 3 part of a placement (its `rows`), as
/// `turned_normal` in `shaders/surface.wgsl` turns it: by the matrix where it scales every
/// way alike (not one long), else by its inverse transpose (its cofactors, with the
/// determinant's sign, made one long), so a thing scaled unevenly is lit as its surface lies.
pub fn turned_normal(rows: [[f32; 3]; 3], n: [f32; 3]) -> [f32; 3] {
    let [a, b, c] = rows;
    let column = |k: usize| [a[k], b[k], c[k]];
    let (x, y, z) = (column(0), column(1), column(2));
    let long = [dot(x, x), dot(y, y), dot(z, z)];
    let lean = [dot(x, y), dot(y, z), dot(z, x)].map(f32::abs);
    let most = long[0].max(long[1]).max(long[2]) * 0.0001;
    let even = (long[0] - long[1]).abs() <= most
        && (long[0] - long[2]).abs() <= most
        && lean[0].max(lean[1]).max(lean[2]) <= most;
    if even {
        return [dot(a, n), dot(b, n), dot(c, n)];
    }
    let cross = |u: [f32; 3], v: [f32; 3]| {
        [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
    };
    let turned = [dot(cross(b, c), n), dot(cross(c, a), n), dot(cross(a, b), n)];
    let sign = if dot(a, cross(b, c)) < 0.0 { -1.0 } else { 1.0 };
    let long = dot(turned, turned).sqrt().max(1e-30);
    turned.map(|v| sign * v / long)
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize(a: [f32; 3]) -> [f32; 3] {
    let long = dot(a, a).sqrt();
    a.map(|n| n / long)
}

mod fog;
mod fog_light;
pub use fog::{covered_pixel, fogged_light, ground_fog, haze, hazed_pixel};
pub use fog_light::{fog_lights, FogLit};

mod brdf;
mod lights;
#[cfg(feature = "wgpu")]
mod read;
mod shadow;
pub use brdf::reflected;
pub use lights::{light, light_with_spot, Reach};
pub use shadow::{block_of, shadow_block, shadow_looks, sunlit, Look};

/// `shaders/surface.wgsl`'s `chance`: four numbers from 0 to 1 that belong to the place
/// `at` (a sixteenth of a metre a cell), whole numbers hashed, so every backend and this
/// say the same to the bit. What a material varies a thing by where it stands with.
pub fn chance(at: [f32; 3]) -> [f32; 4] {
    let cell = at.map(|n| (n * 16.0).floor() as i32 as u32);
    let mut h = cell[0].wrapping_mul(0x9E37_79B1)
        ^ cell[1].wrapping_mul(0x85EB_CA77).wrapping_add(0x1656_67B1)
        ^ cell[2].wrapping_mul(0xC2B2_AE3D);
    std::array::from_fn(|_| {
        h ^= h >> 16;
        h = h.wrapping_mul(0x7FEB_352D);
        h ^= h >> 15;
        h = h.wrapping_mul(0x846C_A68B);
        h ^= h >> 16;
        (h >> 8) as f32 / 16_777_216.0
    })
}

#[cfg(test)]
mod chance_tests {
    /// The twin has the shader's constants, and spreads places a cell apart over 0 to 1.
    #[test]
    fn a_place_s_chance_is_the_shader_s_and_differs_from_the_next_cell_s() {
        let wgsl = include_str!("shaders/surface.wgsl");
        for constant in
            ["0x9E3779B1u", "0x85EBCA77u", "0x165667B1u", "0xC2B2AE3Du", "0x7FEB352Du", "0x846CA68Bu"]
        {
            assert!(wgsl.contains(constant), "surface.wgsl's chance has {constant}");
        }
        assert!(wgsl.contains("floor(at * 16.0)") && wgsl.contains("/ 16777216.0"));
        let here = super::chance([3.0, 0.5, -7.25]);
        assert_eq!(here, super::chance([3.01, 0.51, -7.24]), "one cell, one answer");
        assert_ne!(here, super::chance([3.0625, 0.5, -7.25]), "the next cell's is another");
        let mut sum = [0.0f32; 4];
        for x in 0..1000 {
            let got = super::chance([x as f32 * 0.5 - 200.0, 2.0, x as f32 * 0.25]);
            assert!(got.iter().all(|n| (0.0..1.0).contains(n)));
            sum = std::array::from_fn(|at| sum[at] + got[at]);
        }
        assert!(sum.iter().all(|sum| (450.0..550.0).contains(sum)), "evenly over 0 to 1: {sum:?}");
    }
}
