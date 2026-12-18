//! A glyph as a distance field: each pixel says how far it is from the glyph's edge,
//! in place of how much of it the glyph covers. Drawn from that, a letter is sharp at
//! any size, and its edge can be moved out (an outline) or made soft (a glow).
//!
//! The field is made from the glyph the font library draws, larger, by sums of whole
//! numbers and one square root a pixel, so it is the same bytes on every machine and
//! in a browser.

use crate::ttf::Bitmap;

/// The most pixels a field reaches from a glyph's edge.
pub(crate) const REACH: u32 = 16;

/// How many times larger than a style of `size` its glyphs are drawn to be measured:
/// more for small letters, whose shapes need it, and never a picture past a few
/// hundred pixels a side.
pub(crate) fn finer(size: f32) -> u32 {
    ((192.0 / size) as u32).clamp(1, 4)
}

/// The field of `drawn`, a glyph drawn `finer` times its size: one byte a pixel of
/// the glyph's own size, 128 on its edge, 255 `reach` pixels inside and 0 as far
/// outside, in a box `reach` pixels wider on every side than the glyph's own.
pub(crate) fn field(drawn: &Bitmap, finer: u32, reach: u32) -> Bitmap {
    if drawn.width == 0 {
        return Bitmap::default();
    }
    let fine = finer as i32;
    // The glyph's box in pixels of its own size, and the field's around it.
    let (left, top) = (drawn.left.div_euclid(fine), drawn.top.div_euclid(fine));
    let right = (drawn.left + drawn.width as i32 + fine - 1).div_euclid(fine);
    let bottom = (drawn.top + drawn.height as i32 + fine - 1).div_euclid(fine);
    let (left, top) = (left - reach as i32, top - reach as i32);
    let (width, height) = ((right + reach as i32 - left) as usize, (bottom + reach as i32 - top) as usize);
    // Which of the fine pixels are in the glyph, in the field's box.
    let (wide, high) = (width * finer as usize, height * finer as usize);
    let (shift_x, shift_y) = ((drawn.left - left * fine) as usize, (drawn.top - top * fine) as usize);
    let mut inside = vec![false; wide * high];
    for (row, line) in drawn.pixels.chunks_exact(drawn.width as usize).enumerate() {
        let start = (row + shift_y) * wide + shift_x;
        for (cell, coverage) in inside[start..].iter_mut().zip(line) {
            *cell = *coverage >= 128;
        }
    }
    // Each fine pixel's distance to the nearest one on the other side of the edge;
    // the edge itself is half a pixel nearer.
    let (to_glyph, to_clear) = (nearest(&inside, wide, true), nearest(&inside, wide, false));
    let signed = |x: usize, y: usize| {
        let at = y * wide + x;
        match inside[at] {
            true => 0.5 - to_clear[at],
            false => to_glyph[at] - 0.5,
        }
    };
    let span = (2 * reach * finer) as f32;
    let middle = finer as usize / 2;
    let mut pixels = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let (fx, fy) = (x * finer as usize + middle, y * finer as usize + middle);
            // The pixel's middle is in a fine pixel, or where four of them meet.
            let distance = match finer % 2 {
                1 => signed(fx, fy),
                _ => {
                    (signed(fx - 1, fy - 1) + signed(fx, fy - 1) + signed(fx - 1, fy) + signed(fx, fy)) / 4.0
                }
            };
            pixels.push(((0.5 - distance / span).clamp(0.0, 1.0) * 255.0).round() as u8);
        }
    }
    Bitmap { left, top, width: width as u32, height: height as u32, pixels }
}

/// For every cell, how far the nearest cell that is `wanted` is, between their
/// middles: 0 for a cell that is itself. Two sweeps, each cell taking the nearest of
/// its neighbours' answers (the eight-point sequential distance transform).
fn nearest(cells: &[bool], wide: usize, wanted: bool) -> Vec<f32> {
    const FAR: (i32, i32) = (1 << 14, 1 << 14);
    let high = cells.len() / wide;
    let mut to: Vec<(i32, i32)> =
        cells.iter().map(|cell| if *cell == wanted { (0, 0) } else { FAR }).collect();
    let squared = |(x, y): (i32, i32)| x * x + y * y;
    let take = |to: &mut [(i32, i32)], x: usize, y: usize, dx: i32, dy: i32| {
        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
        if nx < 0 || ny < 0 || nx >= wide as i32 || ny >= high as i32 {
            return;
        }
        let other = to[ny as usize * wide + nx as usize];
        let through = (other.0 + dx, other.1 + dy);
        if squared(through) < squared(to[y * wide + x]) {
            to[y * wide + x] = through;
        }
    };
    for y in 0..high {
        for x in 0..wide {
            for (dx, dy) in [(-1, 0), (0, -1), (-1, -1), (1, -1)] {
                take(&mut to, x, y, dx, dy);
            }
        }
        for x in (0..wide).rev() {
            take(&mut to, x, y, 1, 0);
        }
    }
    for y in (0..high).rev() {
        for x in (0..wide).rev() {
            for (dx, dy) in [(1, 0), (0, 1), (-1, 1), (1, 1)] {
                take(&mut to, x, y, dx, dy);
            }
        }
        for x in 0..wide {
            take(&mut to, x, y, -1, 0);
        }
    }
    to.into_iter().map(|offset| (squared(offset) as f32).sqrt()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_s_field_is_its_distance_to_the_edge() {
        // A square of 8 by 8 pixels, drawn four times its size, its corner at the pen.
        let drawn = Bitmap { left: 0, top: -32, width: 32, height: 32, pixels: vec![255; 32 * 32] };
        let made = field(&drawn, 4, 4);
        assert_eq!((made.left, made.top, made.width, made.height), (-4, -12, 16, 16));
        let at = |x: usize, y: usize| made.pixels[y * 16 + x];
        // A pixel's middle is half a pixel from the edge it is beside: a sixteenth of
        // the field's span either way of 128.
        assert_eq!((at(4, 8), at(3, 8)), (143, 112), "just inside and just outside the left edge");
        assert_eq!((at(5, 7), at(7, 5)), (175, 175), "a pixel and a half in from one edge");
        assert_eq!((at(0, 8), at(8, 15)), (16, 16), "the field's own edge, three and a half out");
        // Past a corner it is further than beside an edge: the diagonal's way.
        assert_eq!(at(3, 3), 103);
        assert_eq!(field(&drawn, 4, 4), made, "making it is repeatable");
        assert_eq!(field(&Bitmap::default(), 4, 4), Bitmap::default(), "a space has no field");
    }

    #[test]
    fn a_glyph_drawn_at_its_own_size_has_a_field_too() {
        let drawn = Bitmap { left: 1, top: -2, width: 2, height: 2, pixels: vec![255, 255, 255, 40] };
        let made = field(&drawn, 1, 2);
        assert_eq!((made.left, made.top, made.width, made.height), (-1, -4, 6, 6));
        assert_eq!(made.pixels[2 * 6 + 2], 159, "inside, half a pixel from the edge");
        assert_eq!(made.pixels[3 * 6 + 3], 96, "the faint pixel is outside");
    }

    #[test]
    fn small_styles_are_measured_finer() {
        assert_eq!([8.0, 48.0, 64.0, 96.0, 200.0].map(finer), [4, 4, 3, 2, 1]);
    }
}
