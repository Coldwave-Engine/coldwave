//! Twin of shaders/shadow.wgsl: sun visibility and its explicit PCF footprint.
use super::{View3, SHADOW_SIDE};

/// One look into the sun's map for a point ([`shadow_looks`]): where, in texels of the whole
/// map (x right, y down), the depth it is compared with, the texels its four looks are kept
/// within (low x, low y, high x, high y: a pixel inside a cascade's square, none for one
/// map), and how much of the point's answer it gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The point in the map, in texels.
    pub texel: [f32; 2],
    /// The depth it is compared with.
    pub near: f32,
    /// Where its four looks are kept: low x, low y, high x, high y, in texels.
    pub within: [f32; 4],
    /// How much of the answer it gives, 0 to 1.
    pub share: f32,
}

/// Where the sun's map is looked up for a point at `at` whose corner's normal is `flat`,
/// as `sunlit` in `shaders/shadow.wgsl` does: one look in one map; in cascades, the
/// nearest that holds the point and, over its edge, the next (or, past the last, none: the
/// share left is lit whole). Empty when the view casts no shadows or no map holds the point.
pub fn shadow_looks(view: &View3, at: [f32; 3], flat: [f32; 3]) -> Vec<Look> {
    let Some(shadow) = view.shadow else { return Vec::new() };
    let side = SHADOW_SIDE as f32;
    let project = |clip: &[f32; 16], lift: f32| {
        let lifted = [0, 1, 2].map(|k| at[k] + flat[k] * lift);
        let row =
            |r: usize| clip[r] * lifted[0] + clip[4 + r] * lifted[1] + clip[8 + r] * lifted[2] + clip[12 + r];
        [row(0) * 0.5 + 0.5, 0.5 - row(1) * 0.5, row(2)]
    };
    let held = |p: [f32; 3]| p.iter().all(|n| (0.0..=1.0).contains(n));
    let cascades: Vec<_> = view.cascades.iter().map_while(|cascade| *cascade).collect();
    if cascades.is_empty() {
        let p = project(&shadow.clip, shadow.lift);
        if !held(p) {
            return Vec::new();
        }
        let within = [f32::NEG_INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::INFINITY];
        return vec![Look {
            texel: [p[0] * side, p[1] * side],
            near: p[2] + shadow.bias,
            within,
            share: 1.0,
        }];
    }
    let points: Vec<[f32; 3]> = cascades.iter().map(|c| project(&c.shadow.clip, c.shadow.lift)).collect();
    let Some(first) = points.iter().position(|p| held(*p)) else { return Vec::new() };
    let look = |k: usize, share: f32| {
        let (cascade, p) = (cascades[k], points[k]);
        let (corner, square) = (cascade.at.map(|n| n as f32), cascade.side as f32);
        // Kept a texel and a half inside the square, as the shader keeps it.
        let texel = [0, 1].map(|axis| {
            (corner[axis] + p[axis].clamp(0.0, 1.0) * square)
                .clamp(corner[axis] + 1.5, corner[axis] + square - 1.5)
        });
        let within = [corner[0] + 1.0, corner[1] + 1.0, corner[0] + square - 1.0, corner[1] + square - 1.0];
        Look { texel, near: p[2] + cascade.shadow.bias, within, share }
    };
    let a = points[first];
    let out = (a[0] * 2.0 - 1.0).abs().max((a[1] * 2.0 - 1.0).abs());
    let t = ((out - 0.9) / 0.1).clamp(0.0, 1.0);
    let fade = t * t * (3.0 - 2.0 * t);
    let next = first + 1;
    match points.get(next) {
        Some(b) if held(*b) => vec![look(first, 1.0 - fade), look(next, fade)],
        Some(_) => vec![look(first, 1.0)],
        None => vec![look(first, 1.0 - fade)],
    }
}

/// The first texel of the four by four block of the map [`sunlit`] reads around `texel`.
pub fn shadow_block(texel: [f32; 2]) -> [i32; 2] {
    texel.map(|n| (n - 1.5).floor() as i32)
}

/// How much of the sun reaches a point by one `look` ([`shadow_looks`]), not yet times
/// its share: `shaders/shadow.wgsl`'s four looks half a texel apart (kept within the
/// look's square), each comparing the four texels around it (as nearer the sun or not)
/// and mixing them by how near it is to each. `depth` gives the map's texel at a column
/// and row of the block from [`shadow_block`] of the look's texel, 0 to 3 each; a look
/// past the map's edge reads its edge.
pub fn sunlit(look: &Look, depth: impl Fn(usize, usize) -> f32) -> f32 {
    let (texel, near, within) = (look.texel, look.near, look.within);
    let first = shadow_block(texel);
    let side = SHADOW_SIDE as i32;
    let read = |x: i32, y: i32| {
        let (x, y) = (x.clamp(0, side - 1), y.clamp(0, side - 1));
        let (column, row) = ((x - first[0]).clamp(0, 3) as usize, (y - first[1]).clamp(0, 3) as usize);
        if near >= depth(column, row) {
            1.0
        } else {
            0.0
        }
    };
    let mut seen = 0.0;
    for (dx, dy) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
        let x = (texel[0] + dx).clamp(within[0], within[2]) - 0.5;
        let y = (texel[1] + dy).clamp(within[1], within[3]) - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as i32, y0 as i32);
        let top = read(x0, y0) * (1.0 - fx) + read(x0 + 1, y0) * fx;
        let bottom = read(x0, y0 + 1) * (1.0 - fx) + read(x0 + 1, y0 + 1) * fx;
        seen += top * (1.0 - fy) + bottom * fy;
    }
    seen * 0.25
}

/// The four by four block of a shadow map (`map`, [`SHADOW_SIDE`] texels a row) from
/// texel `first`, row by row, as [`sunlit`] reads it: a texel past the map's edge is the
/// edge's; a map of another size reads 1 (nothing nearer the sun).
pub fn block_of(map: &[f32], first: [i32; 2]) -> [f32; 16] {
    let side = SHADOW_SIDE as i32;
    let mut out = [1.0; 16];
    for (at, slot) in out.iter_mut().enumerate() {
        let [x, y] = [first[0] + (at % 4) as i32, first[1] + (at / 4) as i32].map(|n| n.clamp(0, side - 1));
        if let Some(depth) = map.get((y * side + x) as usize) {
            *slot = *depth;
        }
    }
    out
}
