//! What each probe of baked light sees (`[render.baked] visibility`): so light does not leak
//! through a wall thinner than the grid's spacing. Without it a surface mixes the eight
//! probes round it by how near each is, and a probe on the far side of a thin wall counts
//! as much as one on its own side.
//!
//! A probe keeps, for each texel of a small octahedral map (the sphere folded onto a square,
//! [`SEEN_SIDE`] texels a side, `reflection.rs`'s fold), the flat face most of the rays
//! through it meet, and the share of them that go on past that face. A surface weighs each of
//! the eight probes round it by how far past the faces that way the point read for it lies (a
//! quarter spacing off the surface; the four texels nearest the way, each asked before they
//! are mixed) and by whether the probe stands in front of it (a smooth backface term), then
//! by how near it is; the weights are made to sum to one.
//!
//! The rest is the visibility of "Dynamic Diffuse Global Illumination with Ray-Traced
//! Irradiance Fields" (Majercik, Guertin, Nowrouzezahrai and McGuire, JCGT 2019), which keeps
//! a mean distance a way and the mean of its square. A face in their place, because a wall
//! seen at a slant is at many distances within one texel, spread wider than a thin wall is
//! thick: a point at its foot on the far side counted as half seen. A face says how far off
//! it is every way, exactly; and the share that goes on past it keeps a post's face, or a
//! leaf's, from hiding what is seen beside it.
//!
//! One mechanism in three places, this file the reference: the lit pass (`baked.wgsl`'s
//! `baked_seen`), live light's tracer on the card (`relight.wgsl`'s `mixed`) and this
//! processor's twin ([`weight`], read by `Baked::light`, which the bake and live light on
//! the processor read).

use crate::reflection::fold;

/// Texels a side of a probe's map.
pub const SEEN_SIDE: usize = 8;
/// Its texels: one a way.
pub(crate) const SEEN: usize = SEEN_SIDE * SEEN_SIDE;

/// How far from a face, over how far off the face is that way, still counts as on it: far
/// less than a thin wall at a probe's distances, and more than half floats round.
const ON_FACE: f32 = 0.01;

/// A probe's map: for each texel, x fastest, the plane of the face most of its rays meet, as
/// `g` where a point `p` from the probe lies on it with `g . p` 1 and past it with more (0
/// where they meet nothing), and the share of its rays that go on past that face, 0 to 1.
pub type Faces = [[f32; 4]; SEEN];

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

/// How far past the faces `map` holds round its way the point `to` from the probe lies, over
/// how far off each is that way: 0 before them all, its four nearest texels each asked alone
/// and mixed by how near each is. And the share of the rays there that go on past the faces
/// it is past.
pub fn past(map: &Faces, to: [f32; 3]) -> [f32; 2] {
    let u = fold(to).map(|v| v * SEEN_SIDE as f32 - 0.5);
    let base = u.map(f32::floor);
    let f = [u[0] - base[0], u[1] - base[1]];
    let [mut past, mut open, mut by] = [0.0f32; 3];
    for k in 0..4 {
        let (ox, oy) = (k & 1, k >> 1);
        let w = (if ox == 1 { f[0] } else { 1.0 - f[0] }) * (if oy == 1 { f[1] } else { 1.0 - f[1] });
        let [x, y, z, share] = map[wrapped(base[0] as i32 + ox, base[1] as i32 + oy)];
        let over = x * to[0] + y * to[1] + z * to[2] - 1.0;
        if over > 0.0 {
            past += over * w;
            open += share * w;
            by += w;
        }
    }
    [past, open / by.max(1e-6)]
}

/// How much the probe at `probe` with `map` counts for a surface at `world` facing `n`,
/// read at `read` (a quarter spacing off it), before how near it is: the backface term
/// times how surely the probe sees the point, crushed below a fifth, never 0.
pub fn weight(map: &Faces, probe: [f32; 3], world: [f32; 3], n: [f32; 3], read: [f32; 3]) -> f32 {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let toward = [0, 1, 2].map(|k| probe[k] - world[k]);
    let near = dot(toward, toward).sqrt();
    let facing = if near > 1e-6 { dot(toward, n) / near } else { 1.0 };
    let back = ((facing + 1.0) * 0.5).max(1e-4);
    let mut w = back * back + 0.2;
    let to = [0, 1, 2].map(|k| read[k] - probe[k]);
    if dot(to, to) > 1e-12 {
        let [past, open] = past(map, to);
        let on = ON_FACE * ON_FACE / (ON_FACE * ON_FACE + past * past);
        w *= open + (1.0 - open) * on;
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

    /// The map of a probe half a metre from an endless flat wall towards +x, `open` of the
    /// rays that meet it going on past.
    fn wall(open: f32) -> Faces {
        std::array::from_fn(|i| match texel_way(SEEN_SIDE, i % SEEN_SIDE, i / SEEN_SIDE) {
            [x, ..] if x > 0.0 => [2.0, 0.0, 0.0, open],
            _ => [0.0; 4],
        })
    }

    /// A point before a flat wall counts as if there were none, and one past it by a twentieth
    /// of its distance next to nothing, seen at any slant; where half the rays go on past the
    /// face, half as much as with none; and a point the probe is behind counts less.
    #[test]
    fn a_point_past_a_flat_wall_counts_next_to_nothing_at_any_slant() {
        let (whole, half, none, at) = (wall(0.0), wall(0.5), [[0.0; 4]; SEEN], [0.0; 3]);
        let n = [-1.0, 0.0, 0.0];
        for (y, z) in (-6..=6).flat_map(|y| (-6..=6).map(move |z| (y as f32 * 0.1, z as f32 * 0.1))) {
            let (before, past) = ([0.499, y, z], [0.525, y, z]);
            assert_eq!(weight(&whole, at, before, n, before), weight(&none, at, before, n, before));
            let (seen, hidden) = (weight(&none, at, past, n, past), weight(&whole, at, past, n, past));
            assert!(hidden < seen * 0.01, "{y} {z}: {hidden} of {seen}");
            let partly = weight(&half, at, past, n, past);
            assert!(partly > seen * 0.49 && partly < seen * 0.56, "{y} {z}: {partly} of {seen}");
        }
        let read = [0.3, 0.0, 0.0];
        let (front, behind) =
            (weight(&whole, at, read, n, read), weight(&whole, at, read, [1.0, 0.0, 0.0], read));
        assert!((front - 1.2).abs() < 1e-6 && behind < front && behind > 0.0, "{front} {behind}");
    }
}
