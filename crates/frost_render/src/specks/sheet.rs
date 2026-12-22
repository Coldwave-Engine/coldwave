//! The engine's effect sheet: the picture a speck names as `image = "effects"`, made here
//! from our own procedural shapes (no file, no third-party art) the first time a world names
//! it. Each shape is a cell of [`CELL`] pixels, a frame of the sheet by its name
//! ([`SHAPES`]), and each pixel holds four channels a speck reads as an effect
//! (`speck_fragment`'s `effect`): red its shape, green its hot core, blue the order it
//! dissolves in as it is eroded (low first), alpha its dark halo. Worked out in 64 bits with
//! `frost_core::math`, so the sheet is the same bytes on every machine and in a browser.

use frost_core::math::{atan2, pow, sqrt};

use crate::frames::Framed;

/// The name a speck's `image` gives the sheet: a bare word, as `Mesh.file = "box"` is, which
/// no file of a game is.
pub(crate) const EFFECTS: &str = "effects";

/// Pixels a side of one shape's cell.
const CELL: u32 = 256;

/// The shapes, by their frame names, left to right and then down, four a row. Each is
/// drawn to be read the way a speck's quad turns: a flame stands up, a streak runs along its
/// width with its head at the right, the others are round.
pub(crate) const SHAPES: [&str; 8] = ["disc", "flame", "spark", "streak", "ring", "crack", "puff", "burst"];

/// Cells across.
const ACROSS: u32 = 4;

/// The sheet's levels, each half the one before (the first whole), as RGBA bytes, and its
/// size: what `Renderer::set_model_picture` takes.
pub(crate) fn levels() -> (u32, u32, Vec<Vec<u8>>) {
    let (wide, high) = (CELL * ACROSS, CELL * SHAPES.len().div_ceil(ACROSS as usize) as u32);
    let mut whole = vec![0u8; (wide * high * 4) as usize];
    for (at, shape) in SHAPES.iter().enumerate() {
        let (left, top) = ((at as u32 % ACROSS) * CELL, (at as u32 / ACROSS) * CELL);
        for y in 0..CELL {
            for x in 0..CELL {
                // From -1 to 1 across the cell, y up, at the pixel's middle.
                let p = [
                    (f64::from(x) + 0.5) / f64::from(CELL) * 2.0 - 1.0,
                    1.0 - (f64::from(y) + 0.5) / f64::from(CELL) * 2.0,
                ];
                let texel = pixel(shape, p).map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
                let i = (((top + y) * wide + left + x) * 4) as usize;
                whole[i..i + 4].copy_from_slice(&texel);
            }
        }
    }
    let mut levels = vec![whole];
    let (mut w, mut h) = (wide, high);
    // Down to a level of 8 pixels a cell: below that, cells would run into each other.
    while w / ACROSS > 8 {
        let last = levels.last().expect("the whole sheet is first");
        let (half_w, half_h) = (w / 2, h / 2);
        let mut next = vec![0u8; (half_w * half_h * 4) as usize];
        for y in 0..half_h {
            for x in 0..half_w {
                for c in 0..4 {
                    let at = |dx: u32, dy: u32| {
                        u32::from(last[(((2 * y + dy) * w + 2 * x + dx) * 4 + c) as usize])
                    };
                    let sum = at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1);
                    next[((y * half_w + x) * 4 + c) as usize] = sum.div_ceil(4).min(255) as u8;
                }
            }
        }
        levels.push(next);
        (w, h) = (half_w, half_h);
    }
    (wide, high, levels)
}

/// The sheet's frames: each shape's cell, by its name.
pub(crate) fn frames() -> impl Iterator<Item = (String, Framed)> {
    SHAPES.iter().enumerate().map(|(at, name)| {
        let (left, top) = ((at as u32 % ACROSS) * CELL, (at as u32 / ACROSS) * CELL);
        ((*name).to_owned(), Framed::whole([left, top, CELL, CELL]))
    })
}

/// A number from 0 to 1 for a lattice point, the same everywhere.
fn hash(x: i64, y: i64, seed: u64) -> f64 {
    let mut z = seed
        ^ (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (y as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// Smooth value noise from 0 to 1.
fn noise(x: f64, y: f64, seed: u64) -> f64 {
    let (fx, fy) = (x.floor(), y.floor());
    let (tx, ty) = (x - fx, y - fy);
    let (ex, ey) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let (ix, iy) = (fx as i64, fy as i64);
    let row = |dy: i64| {
        let (a, b) = (hash(ix, iy + dy, seed), hash(ix + 1, iy + dy, seed));
        a + (b - a) * ex
    };
    let (a, b) = (row(0), row(1));
    a + (b - a) * ey
}

/// Four octaves of [`noise`], from 0 to 1.
fn fbm(x: f64, y: f64, seed: u64) -> f64 {
    let (mut sum, mut amp, mut freq, mut total) = (0.0, 0.5, 1.0, 0.0);
    for octave in 0..4 {
        sum += amp * noise(x * freq, y * freq, seed.wrapping_add(octave));
        total += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    sum / total
}

fn clamp01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

/// Eased from 0 to 1.
fn smooth(x: f64) -> f64 {
    let x = clamp01(x);
    x * x * (3.0 - 2.0 * x)
}

/// The angle between two, from 0 to pi.
fn apart(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(std::f64::consts::TAU);
    d.min(std::f64::consts::TAU - d)
}

/// Bright rays out from the middle: `count` of them, each its own length and width from
/// `seed`, wandering `jag` radians as they go out, through the angle of `p` at its
/// distance `r`.
fn rays(p: [f64; 2], r: f64, count: u32, seed: u64, (long, wide, jag): (f64, f64, f64)) -> f64 {
    let angle = atan2(p[1], p[0]);
    let mut most: f64 = 0.0;
    for k in 0..count {
        let k64 = u64::from(k);
        let base = std::f64::consts::TAU * (f64::from(k) + 0.6 * hash(k as i64, 1, seed)) / f64::from(count);
        // A crack's rays turn sharply here and there as they go out.
        let bends = noise(r * 9.0 + f64::from(k) * 7.0, 0.5, seed.wrapping_add(k64)) - 0.5;
        let fine = noise(r * 31.0 + f64::from(k) * 5.0, 1.5, seed.wrapping_add(k64)) - 0.5;
        let wander = jag * (bends + 0.35 * fine) / r.max(0.15);
        let length = long * (0.55 + 0.45 * hash(k as i64, 2, seed));
        let width = wide * (0.6 + 0.4 * hash(k as i64, 3, seed)) * (1.0 - 0.8 * (r / length).min(1.0));
        let across = r * apart(angle, base + wander);
        let along = smooth((length - r) / (0.35 * length));
        most = most.max(clamp01(1.0 - across / width.max(1e-6)) * along);
    }
    most
}

/// The four channels of `shape` at `p` (from -1 to 1 each way, y up): shape, hot core,
/// dissolve order, halo.
fn pixel(shape: &str, p: [f64; 2]) -> [f64; 4] {
    let [x, y] = p;
    let r = sqrt(x * x + y * y);
    match shape {
        // A soft round glow, its middle white-hot.
        "disc" => {
            let s = clamp01(1.0 - r);
            let n = fbm(x * 3.0, y * 3.0, 11);
            [
                s * s,
                pow(smooth(1.0 - r / 0.45), 2.0),
                clamp01(0.75 * s + 0.25 * n + 0.05),
                pow(clamp01(1.15 - r), 0.8),
            ]
        }
        // An upright tongue of fire: wide at its foot, licked thin to its tip by turbulence,
        // hottest low in its middle, eaten from its tip down.
        "flame" => {
            let t = (y + 0.85) / 1.75;
            if !(0.0..=1.0).contains(&t) {
                return [0.0; 4];
            }
            // Turbulence bends it more the higher it is, and splits its tip into tongues.
            let lick = fbm(x * 2.0, y * 2.4 - 3.0, 23) - 0.5;
            let wide = 0.8 * sqrt(t) * pow(1.0 - t, 1.15) + 0.005;
            let bent = x + 0.55 * lick * t * sqrt(t);
            let ragged = 0.45 * (fbm(x * 5.0, y * 3.5 - 5.0, 41) - 0.5);
            let d = bent.abs() / wide + ragged * t;
            let tongues = smooth(2.5 * (fbm(x * 6.0, y * 3.0 - 7.0, 37) + 0.8 - t));
            let foot = smooth(t / 0.12);
            let s = smooth(3.0 * (1.0 - d)) * foot * tongues;
            let hot = smooth(1.8 * (1.0 - d * 1.4)) * smooth(1.0 - t * 1.6) * foot;
            let order = clamp01(0.6 * (1.0 - t) + 0.4 * fbm(x * 4.0, y * 4.0 - 1.0, 31) + 0.1);
            let halo = smooth(1.2 * (1.0 - d * 0.5)) * smooth((1.0 - t) / 0.6) * smooth(t / 0.05);
            [s, hot, order, halo]
        }
        // A small hot point with four fine rays.
        "spark" => {
            let point = pow(clamp01(1.0 - r / 0.3), 2.0);
            let arm = |a: f64, b: f64| clamp01(1.0 - a.abs() / 0.035) * pow(clamp01(1.0 - b.abs()), 3.0);
            let s = point.max(arm(y, x)).max(arm(x, y) * 0.8);
            [s, pow(clamp01(1.0 - r / 0.18), 2.0), clamp01(1.0 - r), pow(clamp01(1.0 - r / 0.55), 2.0)]
        }
        // A streak along its width, its head at the right: thin, tapering to its tail,
        // white at its head, eaten from its tail.
        "streak" => {
            let along = (x + 1.0) / 2.0;
            let thick = 0.05 + 0.1 * along;
            let d = y.abs() / thick;
            let ends = smooth((0.97 - x) / 0.06) * smooth(along / 0.5);
            let s = smooth(1.0 - d) * ends;
            let halo = smooth(1.0 - y.abs() / (thick * 2.6)) * ends;
            [s, s * pow(along, 3.0), clamp01(along * 0.9 + 0.1), halo]
        }
        // A thin ring, its inner edge hottest, broken up by noise as it is eaten.
        "ring" => {
            let n = fbm(x * 4.0, y * 4.0, 41);
            let s = smooth(1.0 - (r - 0.72).abs() / 0.11) * (0.8 + 0.2 * n);
            let hot = smooth(1.0 - (r - 0.68).abs() / 0.035);
            let halo = smooth(1.0 - (r - 0.72).abs() / 0.26);
            [s, hot, clamp01(0.25 + 0.75 * n), halo]
        }
        // Cracks out from a blow, hot near their middle, over a scorched disc: a mark for the
        // ground, eaten from its tips in.
        "crack" => {
            let lines =
                rays(p, r, 9, 53, (0.95, 0.05, 0.09)).max(0.7 * rays(p, r, 7, 59, (0.6, 0.035, 0.07)));
            let pit = smooth(1.0 - r / 0.16);
            let s = lines.max(pit) * (0.75 + 0.25 * fbm(x * 6.0, y * 6.0, 61));
            let scorch = smooth(1.0 - r / 0.9) * (0.6 + 0.4 * fbm(x * 3.0, y * 3.0, 67));
            let order = clamp01(1.0 - 0.8 * r + 0.25 * (fbm(x * 5.0, y * 5.0, 71) - 0.5));
            [s, s * smooth(1.0 - r / 0.45), order, scorch.max(s)]
        }
        // A billow of smoke or dust, breaking into wisps as it is eaten.
        "puff" => {
            let n = fbm(x * 2.5 + 3.0, y * 2.5, 79);
            let reach = r + 0.45 * (n - 0.5);
            let s = smooth(1.0 - reach / 0.78) * (0.55 + 0.45 * fbm(x * 4.5, y * 4.5, 83));
            let halo = smooth(1.0 - reach / 0.95);
            [s, 0.0, clamp01(0.15 + 0.85 * fbm(x * 3.5, y * 3.5, 89)), halo]
        }
        // A flash: a white middle and uneven rays, dying from its middle out.
        "burst" => {
            let middle = pow(smooth(1.0 - r / 0.4), 2.0);
            let s = middle.max(rays(p, r, 16, 97, (0.98, 0.07, 0.0)));
            let order = clamp01(0.15 + 0.75 * r + 0.15 * (fbm(x * 4.0, y * 4.0, 101) - 0.5));
            [s, pow(smooth(1.0 - r / 0.3), 2.0), order, pow(smooth(1.0 - r / 0.85), 2.0)]
        }
        _ => [0.0; 4],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sheet_has_a_cell_for_every_shape_and_each_is_drawn_inside_its_cell() {
        let (wide, high, levels) = levels();
        assert_eq!((wide, high), (1024, 512));
        assert_eq!(levels.len(), 6, "down to 8 pixels a cell");
        assert_eq!(frames().count(), SHAPES.len());
        let whole = &levels[0];
        for (at, _) in SHAPES.iter().enumerate() {
            let (left, top) = ((at as u32 % ACROSS) * CELL, (at as u32 / ACROSS) * CELL);
            let texel = |x: u32, y: u32| {
                let i = (((top + y) * wide + left + x) * 4) as usize;
                [whole[i], whole[i + 1], whole[i + 2], whole[i + 3]]
            };
            // Nothing of a shape at its cell's corners, so a level below runs into no other.
            for (x, y) in [(0, 0), (CELL - 1, 0), (0, CELL - 1), (CELL - 1, CELL - 1)] {
                assert_eq!(texel(x, y)[0], 0, "{} at its corner", SHAPES[at]);
            }
            let shaped =
                (0..CELL).flat_map(|y| (0..CELL).map(move |x| (x, y))).filter(|&(x, y)| texel(x, y)[0] > 128);
            assert!(shaped.count() > 200, "{} has a shape", SHAPES[at]);
        }
    }

    /// Let go once on a device, as a model's picture is, and made again for a new one: no
    /// file holds it for a host to read again.
    #[test]
    fn a_new_device_gets_the_sheet_again() {
        let mut world = frost_core::World::new();
        let mut renderer = crate::Renderer::new(&mut world).unwrap();
        renderer.remake_effects();
        assert!(!renderer.named.contains_key(EFFECTS), "made only once a world names it");
        let (wide, high, made) = levels();
        renderer.set_model_picture(EFFECTS, wide, high, made).unwrap();
        let at = renderer.named[EFFECTS] as usize;
        (renderer.pictures[at].pixels, renderer.pictures[at].levels) = (Vec::new(), Vec::new());
        renderer.device_changed();
        assert_eq!(renderer.pictures[at].pixels.len(), (wide * high * 4) as usize);
        assert!(!renderer.model_pictures_lost());
    }

    #[test]
    fn the_sheet_is_the_same_bytes_every_time() {
        let hash = |levels: &[Vec<u8>]| {
            levels.iter().flatten().fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(u64::from(*b)))
        };
        assert_eq!(hash(&levels().2), hash(&levels().2));
    }
}
