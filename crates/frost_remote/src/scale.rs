//! Shrinking a captured frame, so a client that shows it small does not move it whole.

/// The size a `width` by `height` frame is given to fit inside `within`, keeping its
/// shape: the smaller of the two bounds decides, a side is at least one pixel, and the
/// frame is never made larger.
pub(crate) fn fit((width, height): (u32, u32), within: (u32, u32)) -> (u32, u32) {
    let share = (f64::from(within.0) / f64::from(width)).min(f64::from(within.1) / f64::from(height));
    if share >= 1.0 {
        return (width, height);
    }
    let side = |full: u32| ((f64::from(full) * share).round() as u32).clamp(1, full);
    (side(width), side(height))
}

/// Shrinks 8-bit RGBA pixels from `from` to the smaller `to`. Smooth, each pixel is the
/// mean of the block of the frame it covers; otherwise it is the pixel at the block's
/// middle, which keeps pixel art hard-edged.
pub(crate) fn shrink(rgba: &[u8], from: (u32, u32), to: (u32, u32), smooth: bool) -> Vec<u8> {
    let (from, to) = ((from.0 as usize, from.1 as usize), (to.0 as usize, to.1 as usize));
    // The block of the frame an output pixel covers along a side: whole pixels, in order,
    // at least one.
    let blocks = |full: usize, small: usize| -> Vec<(usize, usize)> {
        (0..small)
            .map(|at| (at * full / small, ((at + 1) * full / small).max(at * full / small + 1)))
            .collect()
    };
    let (columns, rows) = (blocks(from.0, to.0), blocks(from.1, to.1));
    let mut out = Vec::with_capacity(to.0 * to.1 * 4);
    for &(top, bottom) in &rows {
        if !smooth {
            let line = &rgba[(top + bottom) / 2 * from.0 * 4..][..from.0 * 4];
            for &(left, right) in &columns {
                out.extend_from_slice(&line[(left + right) / 2 * 4..][..4]);
            }
            continue;
        }
        for &(left, right) in &columns {
            let mut sum = [0u32; 4];
            for row in top..bottom {
                for pixel in rgba[(row * from.0 + left) * 4..(row * from.0 + right) * 4].as_chunks::<4>().0 {
                    (0..4).for_each(|channel| sum[channel] += u32::from(pixel[channel]));
                }
            }
            let count = ((bottom - top) * (right - left)) as u32;
            out.extend(sum.map(|total| ((total + count / 2) / count) as u8));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_fits_inside_the_bounds_in_its_own_shape_and_never_grows() {
        assert_eq!(fit((960, 540), (480, 270)), (480, 270));
        assert_eq!(fit((960, 540), (480, 9999)), (480, 270), "the smaller bound wins");
        assert_eq!(fit((960, 540), (9999, 100)), (178, 100));
        assert_eq!(fit((960, 540), (1920, 1080)), (960, 540), "never larger than the frame");
        assert_eq!(fit((960, 540), (1, 1)), (1, 1));
        assert_eq!(fit((960, 2), (10, 10)), (10, 1), "a side is at least one pixel");
    }

    #[test]
    fn smooth_takes_the_mean_of_each_block_and_hard_its_middle_pixel() {
        // Four pixels in a row: black, white, a red and a blue, halved to two.
        let row = [0, 0, 0, 255, 255, 255, 255, 255, 200, 0, 0, 255, 0, 0, 100, 255];
        assert_eq!(shrink(&row, (4, 1), (2, 1), true), [128, 128, 128, 255, 100, 0, 50, 255]);
        assert_eq!(shrink(&row, (4, 1), (2, 1), false), [255, 255, 255, 255, 0, 0, 100, 255]);
        // Three to two: the blocks are one and two pixels wide, and every pixel is used once.
        let three = [10, 0, 0, 255, 20, 0, 0, 255, 40, 0, 0, 255];
        assert_eq!(shrink(&three, (3, 1), (2, 1), true), [10, 0, 0, 255, 30, 0, 0, 255]);
        // Two rows to one.
        let column = [0, 0, 0, 0, 0, 0, 0, 255];
        assert_eq!(shrink(&column, (1, 2), (1, 1), true), [0, 0, 0, 128]);
    }
}
