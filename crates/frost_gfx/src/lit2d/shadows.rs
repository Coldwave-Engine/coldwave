//! 2D shadows in whole numbers (`lights2d`): a shadowed light's 1D map, made here on the
//! CPU from the edges of the occluders in its reach, and how a lit pixel reads it, which
//! `lit.wgsl`'s `shaded` does line for line.
//!
//! - **Bins by diamond angle.** A direction `(x, y)` is its place round the square
//!   `|x| + |y| = 1`: a quarter turn and one division of whole numbers, 128 bins a quarter,
//!   [`BINS`] round. No `atan2`, which GPUs and C libraries each round their own way.
//! - **A bin holds a squared distance** in the unit a lit pixel already measures in: 1024ths
//!   of the light's reach, so `u² + v²` (below 2^20). It is where the ray through the bin's
//!   middle leaves the nearest occluder: the first edge it meets that faces away from the
//!   light (an occluder lights its own pixels). [`OPEN`] where it leaves none in reach.
//! - **Made in world units relative to the light** (16ths of a unit, `i128` products), so
//!   a camera that pans or zooms changes no map, and the renderer keeps each map with the
//!   bytes it was made from.
//! - **Read 1 2 1 across three bins**: a pixel is lit by each bin whose distance it is not
//!   past, by quarters, so a shadow's edge is soft over a bin each side, exactly.

/// Bins round a shadowed light: 128 a quarter turn.
pub const BINS: usize = 512;

/// The most lights a picture draws shadows of: the rows of the maps' picture.
pub const SHADOWED2D: usize = 16;

/// The most occluder edges a picture's shadowed lights take, all of them together.
pub const EDGES2D: usize = 4096;

/// A bin no occluder in reach closes: past every lit pixel's squared distance.
pub const OPEN: u32 = 1 << 20;

/// A light's map: a squared distance in 1024ths of its reach for each bin.
pub type Map = [u32; BINS];

/// An occluder's edge, `[ax, ay, bx, by]` in 16ths of a world unit, y up, its inside on the
/// left of the way from `a` to `b`.
pub type Edge = [i32; 4];

/// `bin`: the bin of a direction `(x, y)`, y up, by its diamond angle, 0 to [`BINS`] - 1
/// anticlockwise from the right.
pub fn bin(x: i32, y: i32) -> i32 {
    wide_bin(i64::from(x), i64::from(y))
}

/// [`bin`] of a direction too long for an `i32`: the same bin.
fn wide_bin(x: i64, y: i64) -> i32 {
    let (quarter, along, round) = if y >= 0 && x > 0 {
        (0, y, x + y)
    } else if x <= 0 && y > 0 {
        (1, -x, y - x)
    } else if y <= 0 && x < 0 {
        (2, -y, -x - y)
    } else {
        (3, x, x - y)
    };
    if round == 0 {
        return 0;
    }
    // `along` is below `round`: 0 to 127 within the quarter.
    quarter * 128 + (along * 128 / round) as i32
}

/// The direction through the middle of bin `at`, in 256ths (`2k + 1` of 256 along).
fn middle(at: usize) -> [i64; 2] {
    let k = (at % 128) as i64;
    let mut direction = [255 - 2 * k, 2 * k + 1];
    for _ in 0..at / 128 {
        direction = [-direction[1], direction[0]];
    }
    direction
}

/// The cross product of `a` and `b`.
fn cross(a: [i128; 2], b: [i128; 2]) -> i128 {
    a[0] * b[1] - a[1] * b[0]
}

/// The map of a light at `at` reaching `reach` (16ths of a world unit) among `edges`: for
/// each edge facing away from the light, each bin it spans takes the squared distance at
/// which the ray through its middle meets it, when nearer than what the bin holds.
pub fn map(at: [i32; 2], reach: i32, edges: &[Edge]) -> Map {
    let mut map = [OPEN; BINS];
    if reach <= 0 {
        return map;
    }
    let reach = i128::from(reach);
    for edge in edges {
        let a = [i128::from(edge[0]) - i128::from(at[0]), i128::from(edge[1]) - i128::from(at[1])];
        let b = [i128::from(edge[2]) - i128::from(at[0]), i128::from(edge[3]) - i128::from(at[1])];
        let along = [b[0] - a[0], b[1] - a[1]];
        // The light on the edge's inside: the edge is where a ray leaves the occluder.
        if cross(along, [-a[0], -a[1]]) <= 0 {
            continue;
        }
        let [from, to] = [a, b].map(|p| wide_bin(p[0] as i64, p[1] as i64));
        // The shorter way round from one end's bin to the other's: an edge not through the
        // light spans less than half a turn.
        let span = (to - from) & 511;
        let (first, count) = if span <= 256 { (from, span) } else { (to, 512 - span) };
        for k in 0..=count {
            let at = ((first + k) & 511) as usize;
            let ray = middle(at).map(i128::from);
            let mut den = cross(ray, along);
            let (mut t, mut s) = (cross(a, along), cross(a, ray));
            if den == 0 {
                continue;
            }
            if den < 0 {
                (den, t, s) = (-den, -t, -s);
            }
            if t < 0 || s < 0 || s > den {
                continue;
            }
            // Where it meets the edge, in 1024ths of the reach (cut towards 0, as a pixel's).
            let u = t * ray[0] * 1024 / (den * reach);
            let v = t * ray[1] * 1024 / (den * reach);
            if u.abs() >= 1024 || v.abs() >= 1024 {
                continue;
            }
            let d2 = (u * u + v * v) as u32;
            map[at] = map[at].min(d2);
        }
    }
    map
}

/// `shaded`: how much of a light reaches a pixel `u`, `v` from it (1024ths of its reach, y
/// up, `d2` their squares' sum) by its `map`, in 4096ths: a quarter for each of the bin's
/// neighbours and a half for the bin whose distance the pixel is not past.
pub fn shaded(map: &Map, u: i32, v: i32, d2: i32) -> i32 {
    let at = bin(u, v);
    let mut lit = 0;
    for (step, weight) in [(-1, 1), (0, 2), (1, 1)] {
        if d2 <= map[((at + step) & 511) as usize] as i32 {
            lit += weight;
        }
    }
    lit * 1024
}

/// The maps as their picture's rows: each bin a 32-bit float of its whole number (below
/// 2^24, exact), little-endian.
#[cfg(feature = "shadows2d")]
pub(crate) fn rows(maps: &[Map]) -> impl Iterator<Item = u8> + '_ {
    maps.iter().take(SHADOWED2D).flatten().flat_map(|bin| (*bin as f32).to_le_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bin_goes_round_anticlockwise_by_quarters() {
        assert_eq!(bin(5, 0), 0);
        assert_eq!(bin(1, 1), 64);
        assert_eq!(bin(0, 7), 128);
        assert_eq!(bin(-3, 0), 256);
        assert_eq!(bin(0, -1), 384);
        assert_eq!(bin(1, -1000), 384, "a hair past straight down");
        assert_eq!(bin(1000, -1), 511);
        assert_eq!(bin(0, 0), 0);
        for at in 0..BINS {
            let [x, y] = middle(at);
            assert_eq!(bin(x as i32, y as i32), at as i32, "the middle of bin {at} is in it");
        }
    }

    /// A box of `half` 16ths each way about `c`, anticlockwise.
    fn square(c: [i32; 2], half: i32) -> Vec<Edge> {
        let corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(|[x, y]| [c[0] + x * half, c[1] + y * half]);
        (0..4)
            .map(|i| [corners[i][0], corners[i][1], corners[(i + 1) % 4][0], corners[(i + 1) % 4][1]])
            .collect()
    }

    #[test]
    fn a_box_shadows_from_its_far_side_and_only_behind_it() {
        // A light at 0 reaching 1600 (100 units), a box of 20 by 20 units at 50 to its right.
        let map = map([0, 0], 1600, &square([800, 0], 160));
        // Straight right, the ray leaves the box at 60 units: 0.6 of the reach, squared.
        assert_eq!(map[0], 614 * 614 + 2 * 2, "60 of 100 units: 614 of 1024, the bin a hair above level");
        assert_eq!(map[256], OPEN, "nothing to its left");
        assert_eq!(map[128], OPEN, "nothing above");
        assert!(map[511] < OPEN && map[1] < OPEN, "the box is wider than a bin");
        // A pixel beyond the box straight right: in shadow; before its far side: lit.
        assert_eq!(shaded(&map, 700, 0, 700 * 700), 0);
        assert_eq!(shaded(&map, 600, 0, 600 * 600), 4096, "inside the box: its own pixels are lit");
        // Straight up from the light: lit wherever.
        assert_eq!(shaded(&map, 0, 900, 900 * 900), 4096);
    }

    #[test]
    fn a_light_inside_an_occluder_is_shadowed_past_its_walls() {
        let map = map([0, 0], 1600, &square([0, 0], 160));
        assert!(map.iter().all(|&d2| d2 < OPEN));
        assert_eq!(shaded(&map, 50, 50, 5000), 4096);
        assert_eq!(shaded(&map, 500, 300, 500 * 500 + 300 * 300), 0);
    }

    #[test]
    fn an_edge_seen_from_its_outside_casts_nothing() {
        // The same box's edges the other way round: their insides away from the box.
        let turned: Vec<Edge> = square([800, 0], 160).iter().map(|e| [e[2], e[3], e[0], e[1]]).collect();
        let map = map([0, 0], 1600, &turned);
        // Now the near side faces away: the shadow starts where the ray reaches the box.
        assert_eq!(map[0], 409 * 409 + 1, "40 of 100 units");
    }

    #[test]
    fn the_largest_numbers_stay_whole() {
        // Edges at the ends of an i32 and a light at the other end: no product overflows.
        let far = [i32::MIN, i32::MIN, i32::MAX, i32::MAX - 7];
        let edges = [far, [far[2], far[3], far[0], far[1]], [i32::MAX, i32::MIN, i32::MIN, i32::MAX]];
        assert_eq!(map([i32::MAX, i32::MIN], i32::MAX, &edges).len(), BINS);
        assert_eq!(map([0, 0], 1, &edges).len(), BINS);
    }
}
