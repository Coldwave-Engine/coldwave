//! 2D normal maps worked out on the CPU, in whole numbers: `normals2d.wgsl` line for line, as
//! the lit quads of a program with the `normals2d` feature run it. `tests/draw/lit2d.rs` holds a
//! device to it byte for byte, and the web test holds both browsers to the native picture.
//!
//! A picture's normal map is on the layer after the picture's, on a shelf of pairs
//! (`shelf.rs`'s `Class::paired`), and a lit quad of it carries a word (`word`) in its last
//! instance word above its layer (`SHIFT`): that it has one, its two mirrors and its turn,
//! made on the CPU by whoever draws (`frost_render`, with `frost_core::math`'s portable sine).
//!
//! Why each step is the same number on every GPU, beside what `lit2d.rs` says:
//!
//! - **The normal's texel is read whole** (`textureLoad`) where the picture's own nearest
//!   read takes its texel, never filtered, and made its levels as the colour is.
//! - **Its length and a light's are floor roots** (`isqrt`): the float root of a whole
//!   number, made right by steps of one until `s² <= x < (s + 1)²`, so a GPU's `sqrt`, which
//!   may round its own way by a few units of the last place, never reaches the answer.
//! - **The rest is `i32` arithmetic** whose largest products are said beside them and are
//!   under 2^31 (`no_product_passes_...` drives each to its bound), each division cut
//!   towards 0 (`quot`).

use super::{quot, shadows, shine, LIGHTS2D, MOST};
use crate::batch::{Quad, INSTANCE_BYTES};

/// Where a lit quad's normal word starts in its instance's last word: its layer is below,
/// under 4,096 on every device (`gfx/shelves.rs` holds a shelf to that many layers).
pub const SHIFT: u32 = 12;

/// A lit quad's normal word: it has a normal map, mirrored across or up (`mirror`), turned
/// anticlockwise by the angle whose cosine and sine are `turn` (in 63rds, -63 to 63).
pub fn word(turn: [i32; 2], mirror: [bool; 2]) -> u32 {
    let sixty_thirds = |v: i32| (v.clamp(-63, 63) + 63) as u32;
    1 | u32::from(mirror[0]) << 1
        | u32::from(mirror[1]) << 2
        | sixty_thirds(turn[0]) << 3
        | sixty_thirds(turn[1]) << 10
}

/// Puts a lit quad's normal word ([`Quad::normal`]) above its layer in its instance's last word.
#[inline]
pub(crate) fn instance(quad: &Quad, instance: &mut [u8; INSTANCE_BYTES]) {
    if quad.normal != 0 && quad.lights.is_some() {
        let last: [u8; 4] = instance[44..48].try_into().expect("four bytes");
        let layer = u32::from_le_bytes(last) & ((1 << SHIFT) - 1);
        instance[44..48].copy_from_slice(&(layer | quad.normal << SHIFT).to_le_bytes());
    }
}

/// `isqrt`: the floor of the square root of `x` (0 to 2^30), exactly.
pub fn isqrt(x: i32) -> i32 {
    let mut s = f64::from(x.max(0)).sqrt() as i32;
    while s * s > x {
        s -= 1;
    }
    while (s + 1) * (s + 1) <= x {
        s += 1;
    }
    s
}

/// `normal2d`: the normal of a normal map's `texel` (levels, 128 flat; red right, green up,
/// blue out of the screen), mirrored and turned by a quad's normal `word`, in 1024ths of one
/// long. A normal of no length is flat.
pub fn normal(texel: [u8; 3], word: u32) -> [i32; 3] {
    let mut n = texel.map(|level| i32::from(level) - 128);
    if word & 2 != 0 {
        n[0] = -n[0];
    }
    if word & 4 != 0 {
        n[1] = -n[1];
    }
    let c = ((word >> 3) & 127) as i32 - 63;
    let s = ((word >> 10) & 127) as i32 - 63;
    // Each at most 63 * 256: the squares' sum under 2^30.
    let t = [c * n[0] - s * n[1], s * n[0] + c * n[1], 63 * n[2]];
    let length = isqrt(t[0] * t[0] + t[1] * t[1] + t[2] * t[2]);
    if length == 0 {
        return [0, 0, 1024];
    }
    t.map(|v| quot(v * 1024, length))
}

/// `lambert`: how much of a light at `u`, `v` (1024ths of its reach, from it to the pixel, y
/// up) and `hz` above the plane a pixel facing `n` takes, in 4096ths.
pub fn lambert(n: [i32; 3], u: i32, v: i32, hz: i32) -> i32 {
    // At most 2 * 1023² + 4096².
    let length = isqrt(u * u + v * v + hz * hz);
    if length == 0 {
        return 4096;
    }
    // Each product at most 2048 * 4096 (a normal's side is under twice 1024: a floor root).
    let dot = n[2] * hz - n[0] * u - n[1] * v;
    (dot.max(0) * 4 / length).min(4096)
}

/// `lit_normal_sum`: [`super::sum`] for a pixel facing `n` ([`normal`]), each light's share
/// times its [`lambert`], an ambient light's as it is; with no normal, `super::sum`.
pub fn sum(
    lights: &[[[i32; 4]; 4]],
    p: [i32; 2],
    word: u32,
    pixel: bool,
    maps: &[shadows::Map],
    n: Option<[i32; 3]>,
) -> [i32; 3] {
    let Some(n) = n else {
        return super::sum(lights, p, word, pixel, maps);
    };
    let mut sum = [0i32; 3];
    for (i, rows) in lights.iter().enumerate().take(LIGHTS2D) {
        if (word >> i) & 1 == 0 {
            continue;
        }
        let (drawn, framed) = (rows[0], rows[1]);
        let d = if pixel {
            [p[0] - framed[0], p[1] - framed[1], framed[2]]
        } else {
            [p[0] - drawn[0], drawn[1] - p[1], drawn[2]]
        };
        let mut given = shine(rows, d[0], d[1], d[2], maps);
        if drawn[3] != 2 && d[0].abs() < d[2] && d[1].abs() < d[2] {
            let share = lambert(n, quot(d[0] * 1024, d[2]), quot(d[1] * 1024, d[2]), framed[3]);
            // At most 16384 * 4096.
            given = given.map(|c| (c * share + 2048) >> 12);
        }
        (0..3).for_each(|c| sum[c] += given[c]);
    }
    sum.map(|s| s.min(MOST))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLAT: [u8; 3] = [128, 128, 255];
    const UNTURNED: [i32; 2] = [63, 0];

    #[test]
    fn a_floor_root_is_exact_wherever_the_float_root_lands() {
        for x in (0..5000).chain([(1 << 30) - 1, 1 << 30, 32_767 * 32_767, 32_767 * 32_767 - 1]) {
            let s = isqrt(x);
            assert!(s * s <= x && (s + 1) * (s + 1) > x, "{x}: {s}");
        }
    }

    #[test]
    fn a_flat_normal_faces_out_and_the_word_mirrors_and_turns_it() {
        let plain = word(UNTURNED, [false, false]);
        assert_eq!(normal(FLAT, plain), [0, 0, 1024]);
        assert_eq!(normal([128; 3], plain), [0, 0, 1024], "no length: flat");
        let right = normal([255, 128, 128], plain);
        assert_eq!(right, [1024, 0, 0]);
        assert_eq!(normal([255, 128, 128], word(UNTURNED, [true, false])), [-1024, 0, 0], "mirrored across");
        assert_eq!(normal([128, 255, 128], word(UNTURNED, [false, true])), [0, -1024, 0], "mirrored up");
        assert_eq!(
            normal([255, 128, 128], word([0, 63], [false, false])),
            [0, 1024, 0],
            "a quarter turn: up"
        );
        // Mirrored first, then turned: right mirrored is left, turned a quarter is down.
        assert_eq!(normal([255, 128, 128], word([0, 63], [true, false])), [0, -1024, 0]);
    }

    #[test]
    fn lambert_is_whole_overhead_and_nothing_facing_away() {
        let up = [0, 0, 1024];
        assert_eq!(lambert(up, 0, 0, 500), 4096, "the light above it");
        assert_eq!(lambert(up, 0, 0, 0), 4096, "at the light: as flat");
        assert_eq!(lambert(up, 1000, 0, 0), 0, "a grazing light");
        // Facing the light (from the pixel to the light is -u, -v).
        assert_eq!(lambert([-1024, 0, 0], 600, 0, 0), 4096);
        assert_eq!(lambert([1024, 0, 0], 600, 0, 0), 0, "facing away");
        let half = lambert(up, 512, 0, 512);
        assert!((2890..2900).contains(&half), "45 degrees: {half}");
    }

    #[test]
    fn no_product_passes_what_an_i32_holds_at_the_largest_numbers() {
        // Overflow panics in a test build: every texel's extreme, every turn and mirror, the
        // widest reach and the highest light.
        for texel in [[0, 0, 0], [255, 255, 255], [0, 255, 0], [255, 0, 255], [1, 254, 0]] {
            for turn in [[63, 63], [-63, -63], [63, -63], [0, 0], [-63, 63]] {
                for mirror in [[false, false], [true, true]] {
                    let n = normal(texel, word(turn, mirror));
                    assert!(n.iter().all(|v| v.abs() <= 2048), "{n:?}");
                    for (u, v, hz) in
                        [(1023, 1023, 4096), (-1023, -1023, 4096), (1023, -1023, 0), (0, 0, 4096)]
                    {
                        let share = lambert(n, u, v, hz);
                        assert!((0..=4096).contains(&share));
                    }
                }
            }
        }
        let reach = 32767;
        let lamp = [[0, 0, reach, 1], [0, 0, reach, 4096], [MOST, MOST, MOST, 0], [0, 4096, -1024, 1024]];
        let all = vec![lamp; LIGHTS2D];
        for p in [[reach - 1, -(reach - 1)], [1, 1], [12345, 23456]] {
            sum(&all, p, u32::MAX, false, &[], Some([2048, -2048, 2048]));
            sum(&all, p, u32::MAX, true, &[], Some([0, 0, 1024]));
        }
        let far = [[1 << 24, 1 << 24, reach, 0], [1 << 24, 1 << 24, reach, 4096], [MOST; 4], [0; 4]];
        assert_eq!(
            sum(&[far], [-(1 << 24), -(1 << 24)], 1, false, &[], Some([0, 0, 1024])),
            [0; 3],
            "far off: none"
        );
    }

    #[test]
    fn with_no_normal_it_is_the_lights_sum_as_ever() {
        let lamp = [[0, 0, 800, 0], [0, 0, 800, 200], [4096, 2048, 1000, 0], [0; 4]];
        for p in [[100, 30], [-300, 500], [0, 0]] {
            assert_eq!(sum(&[lamp], p, 1, false, &[], None), super::super::sum(&[lamp], p, 1, false, &[]));
        }
    }
}
