//! 2D lights worked out on the CPU, in whole numbers: `lit.wgsl` line for line, as the lit
//! quads' pipeline runs it (the `lights2d` feature). As `bloom.rs` is the bloom, this file
//! is the picture, not an estimate of it: `tests/draw/lit2d.rs` holds a device to it byte
//! for byte, and the web test holds both browsers to the native picture.
//!
//! Why each step is the same number on every GPU:
//!
//! - **Every number the shader reads is whole.** A light's place and reach are eighths of
//!   a pixel, its colour 4096ths of a level, a spot's axis 4096ths and its edges 1024ths:
//!   made here, on the CPU, by `block` (Rust's own `f32`, the same on every machine),
//!   and read by the shader as `i32`. The pixel is its centre, `@builtin(position)` made
//!   whole (a whole number and a half, exactly), or in a pixel-perfect game the frame
//!   pixel's, the whole part of its place in the frame's units.
//! - **Every step is `i32` arithmetic with no rounding but the one written**: `+ half` and
//!   a shift, or a division of whole numbers cut towards 0 (written by sign and size, since
//!   GLSL ES leaves a division of a number below 0 to the device). Each product's largest
//!   value is said beside it and is under 2^31 (the tests work the largest out).
//! - **No square root, no sine, no table, no texel between texels.** The falloff is
//!   `(1 - d²/r²)²`, a spot's edge a smooth step of the squared cosine.
//! - **What is read is an 8-bit texel**, made its level by `v * 255 + 0.5` (within
//!   millionths of a whole number: the room is half a level), and **what is written is a
//!   level**, `k / 255`, premultiplied here, through the blend every quad has.

pub mod shadows;

/// 2D normal maps (the `normals2d` feature): what a lit quad of a picture with one reads.
#[cfg(feature = "normals2d")]
pub mod normals;

/// The most lights a frame draws with: the bits of a lit quad's word.
pub const LIGHTS2D: usize = 32;

/// The most light a pixel takes, in 4096ths: four times what shows a picture as it is.
pub const MOST: i32 = 4 * 4096;

/// What kind of light a [`Light2d`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// From its place, to nothing at its reach.
    Point,
    /// A point within a cone.
    Spot,
    /// Everywhere, evenly.
    Ambient,
}

/// One light of a 2D frame, as the renderer gives it to the device.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light2d {
    /// Its place, in the frame's units (the quads' units, y up).
    pub at: [f32; 2],
    /// How far it reaches, in the frame's units.
    pub reach: f32,
    /// What kind it is.
    pub kind: Kind,
    /// Its colour times its energy, in 4096ths of a level a channel (4096: a picture as it is).
    pub color: [i32; 3],
    /// A spot's axis, cosine and sine in 4096ths, and the signed squared cosines of its
    /// outer and inner edges, in 1024ths.
    pub cone: [i32; 4],
    /// Its row in the shadow maps' picture and one ([`Batch::lights`](crate::Batch)), or 0
    /// for a light that casts no shadows.
    pub shadow: u8,
    /// How high above the plane it is, in 1024ths of its reach (0 to 4096), which a normal
    /// map is lit by ([`normals`]).
    #[cfg(feature = "normals2d")]
    pub height: i32,
}

/// Bytes of the lights' block: four rows of four `i32` a light.
pub(crate) const BLOCK_BYTES: usize = LIGHTS2D * 64;

/// Eighths of `v`, rounded, held where the shader's products stay whole.
fn eighths(v: f32) -> i32 {
    (v * 8.0).round().clamp(-(1 << 24) as f32, (1 << 24) as f32) as i32
}

/// The light's rows as the shader reads them, the target `size` pixels and seeing the
/// frame's units through `camera`: its place and reach in the target's pixels (y down) and
/// in the frame's units (y up). A reach is held under 4,096 pixels, where the shader's
/// numbers stay whole.
pub fn rows(light: &Light2d, camera: crate::Camera, size: (u32, u32)) -> [[i32; 4]; 4] {
    let across = size.0 as f32 / (camera.right - camera.left);
    let down = size.1 as f32 / (camera.top - camera.bottom);
    let x = (light.at[0] - camera.left) * across;
    let y = (camera.top - light.at[1]) * down;
    let reach = |v: f32| eighths(v).clamp(0, 32767);
    let kind = match light.kind {
        Kind::Point => 0,
        Kind::Spot => 1,
        Kind::Ambient => 2,
    };
    // Its height, for normal maps (`normals`): a program without them has none.
    #[cfg(not(feature = "normals2d"))]
    let height = 0;
    #[cfg(feature = "normals2d")]
    let height = light.height.clamp(0, 4096);
    [
        [eighths(x), eighths(y), reach(light.reach * across.abs()), kind],
        [eighths(light.at[0]), eighths(light.at[1]), reach(light.reach), height],
        [light.color[0], light.color[1], light.color[2], i32::from(light.shadow)],
        light.cone,
    ]
}

/// The block the lit quads read, for `lights` (at most [`LIGHTS2D`]).
pub(crate) fn block(lights: &[Light2d], camera: crate::Camera, size: (u32, u32)) -> [u8; BLOCK_BYTES] {
    let mut bytes = [0; BLOCK_BYTES];
    for (light, out) in lights.iter().zip(bytes.as_chunks_mut::<64>().0) {
        let words = rows(light, camera, size).into_iter().flatten();
        for (word, chunk) in words.zip(out.as_chunks_mut::<4>().0) {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
    }
    bytes
}

/// Writes the block of a frame with lights, the frame `size` pixels, and after it the rows
/// of its shadow maps' picture ([`shadows::rows`]): before its passes.
pub(crate) fn write<D: crate::run::Device + ?Sized>(
    device: &mut D,
    batch: &crate::Batch<'_>,
    size: (u32, u32),
) {
    let (lights, _maps) = batch.lights;
    if lights.is_empty() {
        return;
    }
    let block = block(lights, batch.camera, size);
    #[cfg(feature = "shadows2d")]
    if !_maps.is_empty() {
        return device.lights2d(&block.into_iter().chain(shadows::rows(_maps)).collect::<Vec<u8>>());
    }
    device.lights2d(&block);
}

/// `quot`: `a / b` for `b` above 0, cut towards 0.
fn quot(a: i32, b: i32) -> i32 {
    if a < 0 {
        -(a.abs() / b)
    } else {
        a / b
    }
}

/// `coned`: a cone's share at signed squared cosine `c` between `low` and `high`, in 4096ths.
fn coned(c: i32, low: i32, high: i32) -> i32 {
    if high <= low {
        return if c >= low { 4096 } else { 0 };
    }
    // At most 2048 * 4096.
    let t = ((c - low).max(0) * 4096 / (high - low)).min(4096);
    let square = (t * t + 2048) >> 12;
    (square * (12288 - 2 * t) + 2048) >> 12
}

/// `shine`: what a light of these rows gives a point `dx`, `dy` (y up) from it within
/// `reach`, all in eighths, in 4096ths of a level a channel; a shadowed light's map is in
/// `maps` at the row its rows name.
pub fn shine(rows: &[[i32; 4]; 4], dx: i32, dy: i32, reach: i32, maps: &[shadows::Map]) -> [i32; 3] {
    let colour = [rows[2][0], rows[2][1], rows[2][2]];
    let kind = rows[0][3];
    if kind == 2 {
        return colour;
    }
    if reach <= 0 || dx.abs() >= reach || dy.abs() >= reach {
        return [0; 3];
    }
    // Each at most 1023: a square under 2^20.
    let u = quot(dx * 1024, reach);
    let v = quot(dy * 1024, reach);
    let d2 = u * u + v * v;
    if d2 >= 1 << 20 {
        return [0; 3];
    }
    let t = 4096 - (d2 >> 8);
    let mut falloff = (t * t + 2048) >> 12;
    if let Some(map) = usize::try_from(rows[2][3] - 1).ok().and_then(|row| maps.get(row)) {
        falloff = (falloff * shadows::shaded(map, u, v, d2) + 2048) >> 12;
    }
    if kind == 1 && d2 > 0 {
        let cone = rows[3];
        // Each product at most 1023 * 4096; `along` at most a hair over 1024.
        let along = (u * cone[0] + v * cone[1]) >> 12;
        // At most about 2^30.
        let c = quot(along * along.abs() * 1024, d2);
        falloff = (falloff * coned(c, cone[2], cone[3]) + 2048) >> 12;
    }
    // At most 16384 * 4096.
    colour.map(|c| (c * falloff + 2048) >> 12)
}

/// `lit_sum`: the light the lights `word` names give the pixel at `p` (eighths), in the
/// target's pixels or, `pixel`, the frame's units, the shadowed ones' maps in `maps`.
pub fn sum(lights: &[[[i32; 4]; 4]], p: [i32; 2], word: u32, pixel: bool, maps: &[shadows::Map]) -> [i32; 3] {
    let mut sum = [0i32; 3];
    for (i, rows) in lights.iter().enumerate().take(LIGHTS2D) {
        if (word >> i) & 1 == 0 {
            continue;
        }
        let given = if pixel {
            shine(rows, p[0] - rows[1][0], p[1] - rows[1][1], rows[1][2], maps)
        } else {
            shine(rows, p[0] - rows[0][0], rows[0][1] - p[1], rows[0][2], maps)
        };
        (0..3).for_each(|c| sum[c] += given[c]);
    }
    sum.map(|s| s.min(MOST))
}

/// `lit_color`: a texel's levels times the quad's colour's, times the light `sum`,
/// premultiplied by the alpha: the four levels written.
pub fn shade(texel: [u8; 4], color: [u8; 4], sum: [i32; 3]) -> [u8; 4] {
    let own: [i32; 4] = std::array::from_fn(|c| (i32::from(texel[c]) * i32::from(color[c]) + 127) / 255);
    let rgb: [i32; 3] = std::array::from_fn(|c| ((own[c] * sum[c] + 2048) >> 12).min(255));
    let covered = rgb.map(|level| (level * own[3] + 127) / 255);
    [covered[0] as u8, covered[1] as u8, covered[2] as u8, own[3] as u8]
}

/// A spot's [`Light2d::cone`] from its axis's cosine and sine and the cosines of its inner
/// and outer edges' angles off the axis (worked out by the caller with a portable sine, the
/// same on every machine): whole within the inner edge, nothing past the outer.
pub fn cone(axis: [f64; 2], inner: f64, outer: f64) -> [i32; 4] {
    let whole = |v: f64| (v * 4096.0).round() as i32;
    let edge = |c: f64| (c * c.abs() * 1024.0).round() as i32;
    [whole(axis[0]), whole(axis[1]), edge(outer.min(inner)), edge(inner)]
}

/// The lit quads' module: the quads' shader `quads` (`crate::QUADS`) with the lit functions
/// after it, made once.
pub(crate) fn module(quads: &str) -> &'static str {
    static MADE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    MADE.get_or_init(|| [quads, crate::LIT_WGSL].concat())
}

impl crate::graph::Graph {
    /// This graph for a game with 2D lights: each pipeline of quads gets the lit quads'
    /// beside it (and their pixel-perfect twin in a pixel-perfect game), so a quad of a lit
    /// layer is drawn lit in whichever pass of layers draws it. The passes are as they were.
    pub fn lit(mut self) -> Self {
        self.raster.lit = true;
        self
    }

    /// The lit pipelines beside the graph's pipelines of quads, of these formats.
    pub(crate) fn lit_pipelines(&self, quads: &[crate::graph::Format]) -> Vec<crate::graph::PipelineKind> {
        #[cfg(feature = "pixel")]
        let pixel = self.raster.pixel;
        #[cfg(not(feature = "pixel"))]
        let pixel = false;
        let twins = |format: &crate::graph::Format| {
            [
                Some(crate::graph::PipelineKind::Lit(*format, false)),
                pixel.then_some(crate::graph::PipelineKind::Lit(*format, true)),
            ]
        };
        quads.iter().filter(|_| self.raster.lit).flat_map(twins).flatten().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`cone`] by degrees, with the machine's own sine (a test's).
    fn spot(angle: f64, inner: f64, outer: f64) -> [i32; 4] {
        let (s, c) = angle.to_radians().sin_cos();
        cone([c, s], inner.to_radians().cos(), outer.to_radians().cos())
    }

    fn point(reach: i32) -> [[i32; 4]; 4] {
        [[0, 0, reach, 0], [0, 0, reach, 0], [4096, 2048, 0, 0], [0; 4]]
    }

    #[test]
    fn a_point_lights_whole_at_its_middle_and_nothing_at_its_reach() {
        let light = point(800);
        assert_eq!(shine(&light, 0, 0, 800, &[]), [4096, 2048, 0]);
        assert_eq!(shine(&light, 800, 0, 800, &[]), [0; 3]);
        assert_eq!(shine(&light, 0, -799, 800, &[]), [0, 0, 0], "a hair inside: nothing left");
        // Half way: (1 - 1/4)² = 0.5625 of it.
        assert_eq!(shine(&light, 400, 0, 800, &[]), [2304, 1152, 0]);
        assert_eq!(shine(&light, -400, 0, 800, &[]), shine(&light, 400, 0, 800, &[]), "even each way");
        let ambient = [[0, 0, 0, 2], [0; 4], [512, 512, 512, 0], [0; 4]];
        assert_eq!(shine(&ambient, 99_999, -5, 0, &[]), [512; 3]);
    }

    #[test]
    fn a_spot_lights_along_its_axis_and_not_behind_it() {
        let mut lamp = point(800);
        lamp[0][3] = 1;
        lamp[3] = spot(90.0, 20.0, 30.0);
        let spot = lamp;
        assert_eq!(lamp[3][..2], [0, 4096], "up");
        assert_eq!(
            shine(&spot, 0, 400, 800, &[]),
            shine(&point(800), 0, 400, 800, &[]),
            "on its axis: whole"
        );
        assert_eq!(shine(&spot, 0, -400, 800, &[]), [0; 3], "behind");
        assert_eq!(shine(&spot, 400, 0, 800, &[]), [0; 3], "to its side");
        let edge = shine(&spot, 160, 400, 800, &[])[0];
        assert!(edge > 0 && edge < 2304, "between its edges, some: {edge}");
    }

    #[test]
    fn a_shade_is_the_picture_at_a_light_of_one_and_clamps_at_white() {
        assert_eq!(shade([200, 100, 50, 255], [255; 4], [4096; 3]), [200, 100, 50, 255]);
        assert_eq!(shade([200, 100, 50, 255], [255; 4], [0; 3]), [0, 0, 0, 255]);
        assert_eq!(shade([200, 100, 50, 255], [255; 4], [MOST; 3]), [255, 255, 200, 255]);
        assert_eq!(shade([255, 255, 255, 128], [255; 4], [4096; 3]), [128, 128, 128, 128], "premultiplied");
    }

    #[test]
    fn no_product_passes_what_an_i32_holds_at_the_largest_numbers() {
        // Overflow panics in a test build: the widest reach, the brightest light, every
        // place round it, a spot at every edge.
        let reach = 32767;
        let mut lamp = [[0, 0, reach, 1], [0, 0, reach, 0], [MOST, MOST, MOST, 0], spot(37.0, 0.0, 180.0)];
        for (dx, dy) in [(0, 0), (reach - 1, 0), (-(reach - 1), reach - 1), (12345, -23456), (1, 1)] {
            shine(&lamp, dx, dy, reach, &[]);
            lamp[3] = spot(-120.0, 60.0, 60.0);
            shine(&lamp, dx, dy, reach, &[]);
        }
        let all = vec![lamp; LIGHTS2D];
        assert_eq!(sum(&all, [3, 4], u32::MAX, false, &[]), [MOST; 3]);
    }
}
