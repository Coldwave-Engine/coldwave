//! A triangle drawn as a quad ([`ShapeKind::Triangle`](crate::ShapeKind::Triangle)): a 2D
//! skin's, its corners where its bones have them. It is a box with a picture to the shapes'
//! pipeline (`batch::runs`), so it needs no pipeline, no buffer and no browser code of its
//! own: its numbers go in the shapes' buffer, in the room a box's take, and `quad.wgsl`'s
//! `shape_vertex` puts the quad's first three corners on the triangle's (the fourth on its
//! third, so the strip's second triangle covers nothing).
//!
//! Its two rows of [`Batch::numbers`](crate::Batch::numbers), from the quad's
//! [`Quad::numbers`](crate::Quad::numbers): the corners' x and y from the quad's middle as
//! parts of its width and height (so a quad grown, mirrored or fitted to the target moves
//! them with it), then their places on the picture, u and v. They are laid in the shapes'
//! buffer as its attributes hold them:
//!
//! | attribute | numbers |
//! | --- | --- |
//! | `shape` | 8 (the kind), x0, y0, x1 |
//! | `more` | y1, x2, y2, a clip's radius |
//! | `corners` | u0, v0, u1, v1 |
//! | `fill` | u2, v2, 0, 0 |
//!
//! and the clip's rectangle where it always is.

use crate::batch::SHAPE_BYTES;

/// Writes the shape of the triangle whose rows are at `row` of `numbers` (none there: a
/// triangle of no size), in the rounded clip `held` holds it in, if any.
pub(crate) fn pack(numbers: &[[f32; 8]], row: u32, held: Option<([f32; 4], f32)>, out: &mut Vec<u8>) {
    let row = row as usize;
    let [x0, y0, x1, y1, x2, y2, ..] = numbers.get(row).copied().unwrap_or_default();
    let [u0, v0, u1, v1, u2, v2, ..] = numbers.get(row + 1).copied().unwrap_or_default();
    let (rect, radius) = held.unwrap_or(([0.0; 4], 0.0));
    let start = out.len();
    let put = |out: &mut Vec<u8>, values: &[f32]| {
        values.iter().for_each(|value| out.extend_from_slice(&value.to_le_bytes()));
    };
    put(out, &[8.0, x0, y0, x1, y1, x2, y2, radius, u0, v0, u1, v1]);
    // A box's three colours: none.
    out.extend_from_slice(&[0; 12]);
    put(out, &rect);
    put(out, &[u2, v2, 0.0, 0.0]);
    debug_assert_eq!(out.len() - start, SHAPE_BYTES);
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_triangle_s_numbers_land_where_the_shader_reads_them() {
        let numbers =
            [[0.0; 8], [-0.5, -0.5, 0.5, -0.5, 0.0, 0.5, 0.0, 0.0], [0.0, 1.0, 1.0, 1.0, 0.5, 0.0, 0.0, 0.0]];
        let mut out = Vec::new();
        super::pack(&numbers, 1, Some(([1.0, 2.0, 3.0, 4.0], 2.0)), &mut out);
        let floats = |at: usize, count: usize| -> Vec<f32> {
            (0..count)
                .map(|k| f32::from_le_bytes(out[at + 4 * k..at + 4 * k + 4].try_into().unwrap()))
                .collect()
        };
        assert_eq!(out.len(), super::SHAPE_BYTES);
        assert_eq!(floats(0, 8), [8.0, -0.5, -0.5, 0.5, -0.5, 0.0, 0.5, 2.0], "shape, more");
        assert_eq!(floats(32, 4), [0.0, 1.0, 1.0, 1.0], "corners: the first two places");
        assert_eq!(&out[48..60], &[0; 12], "no colours");
        assert_eq!(floats(60, 8), [1.0, 2.0, 3.0, 4.0, 0.5, 0.0, 0.0, 0.0], "the clip, then the third place");
    }
}
