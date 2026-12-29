//! What the bake sees of a model's pictures: each triangle's own colour and glow, read from
//! a small level of its pictures at sixteen points spread evenly over it. A picture that paints
//! many things at once (a sheet of glowing strips, most of it dark) gives each triangle its
//! own part of it, not the sheet's mean: a strip glows, the wall beside it does not.

use std::collections::HashMap;

use frost_render::bake::{Scene, Surface};

/// The most texels a side of the level read.
const SIDE: u32 = 128;

/// A picture as the bake reads it: a small level in linear light, its rows wrapping.
pub(super) struct Small {
    width: u32,
    height: u32,
    texels: Vec<[f32; 3]>,
    /// Each texel's alpha.
    alphas: Vec<f32>,
}

impl Small {
    /// A cooked texture's level of at most [`SIDE`] texels a side, else a KTX2 file's level of
    /// at most four times that (made into pixels as the device's are, by the one transcoder)
    /// or a PNG's pixels, averaged in linear light down to it: a KTX2 file's own smaller
    /// levels are its blocks' and bleed a strip of colour round the dark beside it.
    pub(super) fn of(bytes: &[u8]) -> Option<Self> {
        let linear = |p: &[u8; 4]| [0, 1, 2].map(|c| frost_core::linear_of(p[c]));
        if let Some((width, height, rgba)) = frost_assets::Texture::level_within(bytes, SIDE) {
            let texels = rgba.as_chunks::<4>().0.iter().map(linear).collect();
            let alphas = rgba.as_chunks::<4>().0.iter().map(|p| f32::from(p[3]) / 255.0).collect();
            return Some(Self { width, height, texels, alphas });
        }
        #[cfg(feature = "basis")]
        if let Some((file, skip)) = frost_assets::Texture::ktx2_in(bytes) {
            let head = frost_assets::ktx2::head(file).ok()?;
            let size = |level| frost_assets::level_size(head.width, head.height, level);
            let fits = |l: &u32| size(*l).0.max(size(*l).1) <= 4 * SIDE;
            let level = (skip..head.levels).find(fits).unwrap_or(head.levels - 1);
            let made = frost_assets::ktx2::made(file, level, frost_assets::ktx2::Into::Rgba8).ok()?;
            return Some(Self::averaged(made.width, made.height, made.levels.first()?));
        }
        let (w, h, rgba) = frost_assets::image::decode(bytes).ok()?;
        Some(Self::averaged(w, h, &rgba))
    }

    /// RGBA pixels `w` by `h` averaged in linear light down to at most [`SIDE`] a side.
    fn averaged(w: u32, h: u32, rgba: &[u8]) -> Self {
        let linear = |p: &[u8; 4]| [0, 1, 2].map(|c| frost_core::linear_of(p[c]));
        let step = w.max(h).div_ceil(SIDE).max(1);
        let (width, height) = (w.div_ceil(step), h.div_ceil(step));
        let pixels: Vec<[f32; 3]> = rgba.as_chunks::<4>().0.iter().map(linear).collect();
        let mut texels = vec![[0.0f32; 3]; (width * height) as usize];
        let mut alphas = vec![0.0f32; texels.len()];
        let mut counts = vec![0u32; texels.len()];
        for y in 0..h {
            for x in 0..w {
                let at = ((y / step) * width + x / step) as usize;
                let pixel = pixels[(y * w + x) as usize];
                (0..3).for_each(|c| texels[at][c] += pixel[c]);
                alphas[at] += f32::from(rgba[((y * w + x) * 4 + 3) as usize]) / 255.0;
                counts[at] += 1;
            }
        }
        texels.iter_mut().zip(&counts).for_each(|(t, n)| *t = t.map(|v| v / (*n).max(1) as f32));
        alphas.iter_mut().zip(&counts).for_each(|(a, n)| *a /= (*n).max(1) as f32);
        Self { width, height, texels, alphas }
    }

    /// The texel `uv` falls in, the picture repeating.
    fn at(&self, [u, v]: [f32; 2]) -> usize {
        let wrap = |t: f32, n: u32| ((t - t.floor()) * n as f32).floor().clamp(0.0, (n - 1) as f32) as u32;
        (wrap(v, self.height) * self.width + wrap(u, self.width)) as usize
    }
}

/// Where a triangle's pictures are read, as weights of its three corners: the middles of the
/// sixteen triangles it cuts into by quarters of its sides, so each point stands for an
/// equal share of it, a small bright spot of a glow picture (a lamp's eye) is met wherever
/// its corners fall, and no point lies on a quarter of the picture, where a texel's edge
/// would decide by a rounding which side it reads (a model whose corners are packed has
/// its uvs a rounding off).
const POINTS: [[f32; 3]; 16] = {
    let mut out = [[0.0; 3]; 16];
    let mut at = 0;
    let mut i = 0;
    while i < 4 {
        let mut j = 0;
        while i + j < 4 {
            let (a, b) = ((i as f32 + 1.0 / 3.0) / 4.0, (j as f32 + 1.0 / 3.0) / 4.0);
            out[at] = [a, b, 1.0 - a - b];
            at += 1;
            if i + j < 3 {
                let (a, b) = ((i as f32 + 2.0 / 3.0) / 4.0, (j as f32 + 2.0 / 3.0) / 4.0);
                out[at] = [a, b, 1.0 - a - b];
                at += 1;
            }
            j += 1;
        }
        i += 1;
    }
    out
};

/// A part's pictures, base and glow, by name, the texture transform they are read through
/// (offset x and y, turn in radians, scale x and y), and the alpha under which nothing of it
/// is drawn.
pub(super) type Paint = ([Option<String>; 2], [f32; 5], f32);

/// Gives each triangle of `scene` whose surface has pictures a surface of its own: the
/// surface's colour and glow times the mean of its pictures' at [`POINTS`] over it. Gives back
/// the share of each triangle that is drawn: 1, but for one its picture cuts out.
pub(super) fn paint(scene: &mut Scene, paints: &[Paint], small: &HashMap<&String, Small>) -> Vec<f32> {
    let surfaces = scene.surfaces.clone();
    let mut drawn = vec![1.0; scene.triangles.len()];
    for (t, uvs) in scene.uvs.iter().enumerate() {
        let id = scene.surface_of[t] as usize;
        let ([base, glow], look, cut) = &paints[id];
        if base.is_none() && glow.is_none() {
            continue;
        }
        let [ox, oy, turn, sx, sy] = *look;
        // The turn's cosine and sine by frost_core's turn (libm): the same bits everywhere.
        let [x, _, _, w] = frost_core::quat::turn(0.0, f64::from(turn).to_degrees(), 0.0);
        let (c, s) = ((w * w - x * x) as f32, (2.0 * w * x) as f32);
        let placed = |[u, v]: [f32; 2]| {
            let (x, y) = (u * sx, v * sy);
            [c * x + s * y + ox, c * y - s * x + oy]
        };
        let points =
            POINTS.map(|[a, b, c]| placed([0, 1].map(|k| a * uvs[0][k] + b * uvs[1][k] + c * uvs[2][k])));
        let read = |name: &Option<String>| -> [f32; 3] {
            let Some(picture) = name.as_ref().and_then(|name| small.get(name)) else { return [1.0; 3] };
            let mut sum = [0.0f32; 3];
            for point in points {
                let texel = picture.texels[picture.at(point)];
                (0..3).for_each(|k| sum[k] += texel[k] / POINTS.len() as f32);
            }
            sum
        };
        let (b, g) = (read(base), read(glow));
        if let Some(picture) = base.as_ref().and_then(|name| small.get(name)).filter(|_| *cut > 0.0) {
            let kept = points.iter().filter(|point| picture.alphas[picture.at(**point)] >= *cut).count();
            drawn[t] = kept as f32 / POINTS.len() as f32;
        }
        let was = surfaces[id];
        scene.surfaces.push(Surface {
            albedo: [0, 1, 2].map(|k| was.albedo[k] * b[k]),
            glow: [0, 1, 2].map(|k| was.glow[k] * g[k]),
            double_sided: was.double_sided,
        });
        scene.surface_of[t] = scene.surfaces.len() as u32 - 1;
    }
    drawn
}
