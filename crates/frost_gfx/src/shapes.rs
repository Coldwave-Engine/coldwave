//! Shapes on the device (`shaders/skin.wgsl`): a posed thing's corners moved by the shapes its
//! pose weighs (a smile, a closed lid), before its joints bend them, so the picture, every
//! shadow, the depth and the motion have the same corners (a coat of fur has none of them yet).
//! No picture is bound for them: a lit part binds as many as WebGL2 has.
//!
//! What a shape does lies in the picture of the mesh's corners (`skin.rs`), after their
//! joints: a texel a corner from the first it moves to the last, how far, and how the normal
//! changes as one whole number ([`packed`]); and in the picture's last row a texel a shape
//! ([`ROW`] of them at most; the cook refuses a model with more): its first corner, how many, and its first texel. A corner some
//! shape moves says so by its first joint, written less than nought, so every other corner, and
//! every mesh with no shape, reads what it did.
//!
//! How much of each a body has lies among the frame's joints, in the places of the two before
//! its own first ([`shape_texels`]), so the frame before's are there as its joints are, and a
//! mesh with no shapes counts the same joints. At most [`AT_ONCE`] are drawn at once
//! ([`shapes_shown`]).

use crate::skin::{MOST_ROWS, ROW, TEXEL};

/// The most shapes a body is drawn with at once: `AT_ONCE` in `skin.wgsl`, as many as the
/// texels of [`SHAPE_JOINTS`] hold. A face of the engine's has eight at most, and a blink two.
pub const AT_ONCE: usize = 12;

/// How many joints' places the weights take, before the first of a body's: six texels.
/// `SHAPE_JOINTS` in `skin.wgsl`.
pub const SHAPE_JOINTS: u32 = 2;

/// How one shape moves the corners of a mesh ([`crate::MeshData::shapes`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShapeMoves {
    /// Which of the body's shapes: the place of its weight in what [`shape_texels`] is given.
    pub shape: u32,
    /// The corners it moves, in order: how far, and how the normal changes, at a weight of 1.
    pub corners: Vec<(u32, [f32; 3], [f32; 3])>,
}

/// The shapes a body of these `weights` is drawn with, and how much of each, in the shapes'
/// order: all it weighs, or of more than twelve those that weigh most. Then one that
/// weighs little more than the most of those left out (less than a quarter more) is drawn with
/// less than its weight, down to none of it at that weight: one takes another's place with
/// nothing of either shown, so no face jumps.
pub fn shapes_shown(weights: &[f32]) -> Vec<(usize, f32)> {
    let mut most: Vec<(usize, f32)> =
        weights.iter().copied().enumerate().filter(|(_, weight)| *weight != 0.0).collect();
    if most.len() > AT_ONCE {
        most.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()).then(a.0.cmp(&b.0)));
        let left = most[AT_ONCE].1.abs();
        most.truncate(AT_ONCE);
        for (_, weight) in &mut most {
            *weight *= ((weight.abs() - left) / (left * 0.25)).min(1.0);
        }
        most.retain(|(_, weight)| *weight != 0.0);
        most.sort_by_key(|(shape, _)| *shape);
    }
    most
}

/// The texels a body's weights take among the frame's joints: which shape (counted from 1, 0
/// ending them) and how much of it, two a texel, of those [`shapes_shown`].
pub fn shape_texels(weights: &[f32]) -> [[f32; 4]; 3 * SHAPE_JOINTS as usize] {
    let mut out = [[0.0; 4]; 3 * SHAPE_JOINTS as usize];
    for (at, (shape, weight)) in shapes_shown(weights).into_iter().enumerate() {
        out[at / 2][at % 2 * 2] = (shape + 1) as f32;
        out[at / 2][at % 2 * 2 + 1] = weight;
    }
    out
}

/// A change of normal as one whole number a float holds: 127ths, a byte each, 127 for none.
fn packed(normal: [f32; 3]) -> f32 {
    let [x, y, z] = normal.map(|c| ((c * 127.0).round().clamp(-127.0, 127.0) + 127.0) as u32);
    (x | y << 8 | z << 16) as f32
}

/// How many texels `shapes` take after the corners' joints, but for the last row.
fn texels(shapes: &[ShapeMoves]) -> usize {
    let wide = |moves: &ShapeMoves| match (moves.corners.first(), moves.corners.last()) {
        (Some(first), Some(last)) => (last.0 - first.0) as usize + 1,
        _ => 0,
    };
    shapes.iter().map(wide).sum()
}

/// Whether a mesh of `corners` corners has room in its picture for `shapes`.
pub fn shapes_fit(corners: usize, shapes: &[ShapeMoves]) -> bool {
    corners * 2 + texels(shapes) <= (MOST_ROWS as usize - 1) * ROW as usize
}

/// Makes `out`, the corners' texels, whole rows, with `shapes` after them, the corners they move
/// marked, and the row that says where each is: the rows the picture has then. A mesh with no
/// shapes, or with no room for them, has none of that.
pub(crate) fn add(out: &mut Vec<u8>, corners: usize, shapes: &[ShapeMoves]) -> u32 {
    let shapes = if shapes_fit(corners, shapes) { shapes } else { &[] };
    let whole = (corners * 2 + texels(shapes)).div_ceil(ROW as usize).max(1);
    let rows = whole + usize::from(!shapes.is_empty());
    out.resize(rows * ROW as usize * TEXEL, 0);
    let mut write = |texel: usize, values: [f32; 4]| {
        for (bytes, value) in out[texel * TEXEL..][..TEXEL].as_chunks_mut::<4>().0.iter_mut().zip(values) {
            *bytes = value.to_le_bytes();
        }
    };
    let mut next = corners * 2;
    let mut moved = vec![false; corners];
    for moves in shapes {
        let (Some(first), Some(last)) = (moves.corners.first(), moves.corners.last()) else { continue };
        let (first, count) = (first.0, last.0 - first.0 + 1);
        write(
            (rows - 1) * ROW as usize + moves.shape as usize,
            [first as f32, count as f32, next as f32, 0.0],
        );
        for at in next..next + count as usize {
            write(at, [0.0, 0.0, 0.0, packed([0.0; 3])]);
        }
        for (corner, place, normal) in &moves.corners {
            write(next + (corner - first) as usize, [place[0], place[1], place[2], packed(*normal)]);
            moved[*corner as usize] = true;
        }
        next += count as usize;
    }
    for corner in (0..corners).filter(|corner| moved[*corner]) {
        let first = &mut out[corner * 2 * TEXEL..][..4];
        let joint = f32::from_le_bytes(first.try_into().expect("four bytes"));
        first.copy_from_slice(&(-1.0 - joint).to_le_bytes());
    }
    rows as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_is_drawn_with_the_twelve_shapes_that_weigh_most_in_the_shapes_order() {
        let pairs = |weights: &[f32]| -> Vec<(u32, f32)> {
            let texels = shape_texels(weights);
            let pairs = texels.iter().flat_map(|t| [(t[0] as u32, t[1]), (t[2] as u32, t[3])]);
            pairs.take_while(|(shape, _)| *shape != 0).collect()
        };
        assert_eq!(pairs(&[]), []);
        assert_eq!(pairs(&[0.0, 0.5, 0.0, -0.25]), [(2, 0.5), (4, -0.25)]);
        // Twelve are drawn whole; of fourteen the least two go.
        let mut fourteen = vec![0.5; 14];
        [fourteen[0], fourteen[7], fourteen[9]] = [0.1, -0.8, 0.05];
        let most = pairs(&fourteen);
        let which: Vec<u32> = most.iter().map(|(shape, _)| *shape).collect();
        assert_eq!(which, [2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 13, 14]);
        assert_eq!([most[0].1, most[6].1], [0.5, -0.8], "and the others at their weight");
        [fourteen[0], fourteen[9]] = [0.0; 2];
        assert_eq!(pairs(&fourteen).len(), 12);
    }

    /// A blink over a face of twelve shapes: as the lid closes it takes the place of the least
    /// of them, and no weight drawn goes by more in a step than the lid does by some.
    #[test]
    fn a_shape_that_takes_anothers_place_does_not_jump() {
        let drawn = |lid: f32| {
            let mut weights = [0.3; 13];
            (weights[3], weights[12]) = (0.2, lid);
            let mut out = [0.0f32; 13];
            shapes_shown(&weights).into_iter().for_each(|(shape, weight)| out[shape] = weight);
            out
        };
        assert_eq!((drawn(0.0)[3], drawn(1.0)[3], drawn(1.0)[12]), (0.2, 0.0, 1.0));
        for step in 0..1000 {
            let [a, b] = [step, step + 1].map(|at| drawn(at as f32 / 1000.0));
            let jump = a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(jump < 0.01, "{jump} in the step from {step}");
        }
    }

    #[test]
    fn shapes_lie_after_the_corners_with_a_row_that_says_where() {
        let data = crate::MeshData {
            positions: vec![[0.0; 3]; 5],
            joints: vec![[3, 1, 0, 0]; 5],
            weights: vec![[0.5, 0.5, 0.0, 0.0]; 5],
            shapes: vec![
                ShapeMoves {
                    shape: 6,
                    corners: vec![(1, [0.1, 0.2, 0.3], [1.0, 0.0, -1.0]), (3, [0.4; 3], [0.0; 3])],
                },
                ShapeMoves { shape: 2, corners: vec![(4, [0.5; 3], [0.0; 3])] },
            ],
            ..Default::default()
        };
        let (bytes, size) = crate::skin::corner_texels(&data).expect("skinned");
        assert_eq!((size, bytes.len()), ([ROW, 2], 2 * ROW as usize * TEXEL));
        let texel = |at: usize| -> [f32; 4] {
            std::array::from_fn(|k| f32::from_le_bytes(bytes[at * TEXEL + k * 4..][..4].try_into().unwrap()))
        };
        // Corners 1, 3 and 4 are moved, and say so.
        assert_eq!([0, 1, 2, 3, 4].map(|corner| texel(corner * 2)[0]), [3.0, -4.0, 3.0, -4.0, -4.0]);
        assert_eq!(texel(ROW as usize + 6), [1.0, 3.0, 10.0, 0.0]);
        assert_eq!(texel(ROW as usize + 2), [4.0, 1.0, 13.0, 0.0]);
        assert_eq!(texel(10), [0.1, 0.2, 0.3, (254 | 127 << 8) as f32]);
        assert_eq!(texel(11), [0.0, 0.0, 0.0, (127 | 127 << 8 | 127 << 16) as f32]);
        assert_eq!(texel(13)[..3], [0.5; 3]);
    }
}
