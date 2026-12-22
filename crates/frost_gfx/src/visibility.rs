//! What each probe of baked light sees (`[render.baked] visibility`): so light does not leak
//! through a wall thinner than the grid's spacing. Without it a surface mixes the eight
//! probes round it by how near each is, and a probe on the far side of a thin wall counts
//! as much as one on its own side.
//!
//! A probe keeps, for each texel of a small octahedral map (the sphere folded onto a square,
//! [`SEEN_SIDE`] texels a side, `reflection.rs`'s fold), the mean distance to what its rays
//! that way meet and the mean of its square, distances held to [`SEEN_FAR`] spacings. A
//! surface weighs each of the eight probes round it by how likely the probe sees it
//! (Chebyshev's bound from those two moments, the distance to the point read a quarter
//! spacing off the surface) and by whether the probe stands in front of it (a smooth
//! backface term), then by how near it is; the weights are made to sum to one. This is the
//! visibility of "Dynamic Diffuse Global Illumination with Ray-Traced Irradiance Fields"
//! (Majercik, Guertin, Nowrouzezahrai and McGuire, JCGT 2019), with its constants.
//!
//! One mechanism in three places, this file the reference: the lit pass (`baked.wgsl`'s
//! `baked_seen`), live light's tracer on the card (`relight.wgsl`'s `seen`) and this
//! processor's twin ([`weight`], read by `Baked::light`, which the bake and live light on
//! the processor read).

use crate::reflection::fold;

/// Texels a side of a probe's map of distances.
pub const SEEN_SIDE: usize = 8;
/// Its texels: one a way.
pub const SEEN: usize = SEEN_SIDE * SEEN_SIDE;
/// How far a probe's distances reach, in its grid's spacings: a ray that meets nothing
/// nearer counts as meeting something this far.
pub const SEEN_FAR: f32 = 2.0;

/// The least variance a texel's distances are taken to have, over the square of their mean:
/// where every ray met a flat wall at one distance the two moments cancel to nothing, and
/// what is left is how each device rounds `mean * mean - square` (fused or not), which
/// would choose between probes that cannot see a point. A hundredth of the mean, as a
/// spread, is far below a wall's thickness at a probe's distances.
pub const VARIANCE: f32 = 1e-4;

/// A probe's map: for each texel, x fastest, the mean distance to what its rays that way
/// meet and the mean of the distance's square, in metres.
pub type Moments = [[f32; 2]; SEEN];

/// The texel of the map at `x`, `y`, where one past an edge is the texel across it: the
/// octahedral map's edges fold onto themselves mirrored, a corner onto the opposite one.
pub fn wrapped(x: i32, y: i32) -> usize {
    let n = SEEN_SIDE as i32;
    let (mut x, mut y) = (x, y);
    if x < 0 {
        (x, y) = (0, n - 1 - y);
    } else if x >= n {
        (x, y) = (n - 1, n - 1 - y);
    }
    if y < 0 {
        (x, y) = (n - 1 - x, 0);
    } else if y >= n {
        (x, y) = (n - 1 - x, n - 1);
    }
    (x + n * y) as usize
}

/// The mean distance and mean square the map gives along `dir` (one long): its four
/// nearest texels mixed by how near each is.
pub fn along(map: &Moments, dir: [f32; 3]) -> [f32; 2] {
    let u = fold(dir).map(|v| v * SEEN_SIDE as f32 - 0.5);
    let base = u.map(f32::floor);
    let f = [u[0] - base[0], u[1] - base[1]];
    let mut out = [0.0f32; 2];
    for k in 0..4 {
        let (ox, oy) = (k & 1, k >> 1);
        let w = (if ox == 1 { f[0] } else { 1.0 - f[0] }) * (if oy == 1 { f[1] } else { 1.0 - f[1] });
        let texel = map[wrapped(base[0] as i32 + ox, base[1] as i32 + oy)];
        out[0] += texel[0] * w;
        out[1] += texel[1] * w;
    }
    out
}

/// How much the probe at `probe` with `map` counts for a surface at `world` facing `n`,
/// read at `read` (a quarter spacing off it), before how near it is: the backface term
/// times Chebyshev's bound where the point is past the mean distance, crushed below a
/// fifth, never 0.
pub fn weight(map: &Moments, probe: [f32; 3], world: [f32; 3], n: [f32; 3], read: [f32; 3]) -> f32 {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let toward = [0, 1, 2].map(|k| probe[k] - world[k]);
    let near = dot(toward, toward).sqrt();
    let facing = if near > 1e-6 { dot(toward, n) / near } else { 1.0 };
    let back = ((facing + 1.0) * 0.5).max(1e-4);
    let mut w = back * back + 0.2;
    let to = [0, 1, 2].map(|k| read[k] - probe[k]);
    let far = dot(to, to).sqrt();
    if far > 1e-6 {
        let [mean, square] = along(map, to.map(|v| v / far));
        if far > mean {
            let variance = (mean * mean - square).abs().max(VARIANCE * mean * mean);
            let past = far - mean;
            let chance = variance / (variance + past * past);
            w *= chance * chance * chance;
        }
    }
    w = w.max(1e-6);
    if w < 0.2 {
        w *= w * w / 0.04;
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reflection::texel_way;

    /// Each texel one past an edge is the texel whose middle is the same way's nearest:
    /// across the fold, the map is the same sphere.
    #[test]
    fn a_texel_past_the_edge_is_the_one_across_the_fold() {
        let n = SEEN_SIDE as i32;
        let way = |i: usize| texel_way(SEEN_SIDE, i % SEEN_SIDE, i / SEEN_SIDE);
        let near = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        for (x, y) in [(-1, 3), (n, 0), (2, -1), (5, n), (-1, -1), (n, n), (-1, n)] {
            // The way one texel past the edge stands for, unfolded from outside the square.
            let past = [x, y].map(|v| (v as f32 + 0.5) / n as f32);
            let mirrored = past.map(|v| {
                if v < 0.0 {
                    -v
                } else if v > 1.0 {
                    2.0 - v
                } else {
                    v
                }
            });
            let flip = [x, y].map(|v| v < 0 || v >= n);
            let u = match flip {
                [true, false] => [mirrored[0], 1.0 - mirrored[1]],
                [false, true] => [1.0 - mirrored[0], mirrored[1]],
                [true, true] => [1.0 - mirrored[0], 1.0 - mirrored[1]],
                _ => mirrored,
            };
            let expected = crate::reflection::unfold(u);
            let best = (0..SEEN).max_by(|&a, &b| near(way(a), expected).total_cmp(&near(way(b), expected)));
            assert_eq!(wrapped(x, y), best.unwrap(), "{x} {y}");
        }
    }

    /// A probe seeing a wall 0.5 m off every way counts fully for a point before the wall
    /// and next to nothing for one past it; a point behind the probe's back counts less.
    #[test]
    fn a_point_past_what_the_probe_sees_counts_next_to_nothing() {
        let map: Moments = [[0.5, 0.25]; SEEN];
        let at = [0.0; 3];
        let before = weight(&map, at, [0.3, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.3, 0.0, 0.0]);
        let past = weight(&map, at, [0.7, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.7, 0.0, 0.0]);
        let behind = weight(&map, at, [0.3, 0.0, 0.0], [1.0, 0.0, 0.0], [0.3, 0.0, 0.0]);
        assert!((before - 1.2).abs() < 1e-6, "{before}");
        assert!(past < 1e-12, "{past}");
        assert!(behind < before && behind > 0.0, "{behind}");
        assert_eq!(along(&map, [0.0, -1.0, 0.0]), [0.5, 0.25]);
    }
}
