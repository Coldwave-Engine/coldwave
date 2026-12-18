//! The bloom's three effects worked out on the CPU, in whole numbers: `effects/bright.wgsl`,
//! `effects/blur.wgsl` and `effects/add.wgsl` line for line, as they run when every target
//! they read and the one they write hold 8-bit colour. There the effects count in levels
//! (0 to 255) with `i32` alone, so this file is not an estimate of the picture: it is the
//! picture, on any device. `tests/draw/bloom.rs` holds a device to it byte for byte, and
//! the web test holds both browsers to it (`crates/frost_cli/tests/web.rs`).
//!
//! Why each step is the same number on every GPU:
//!
//! - **What is read is a whole pixel** (`textureLoad`), never a place between pixels: no
//!   sampler weighs anything. An 8-bit pixel comes back as `k / 255` to within a float's
//!   last places, and `i32(v * 255.0 + 0.5)` is `k` whatever those places are (and whether
//!   or not a compiler fuses the multiply and the add: the error is millionths, the room
//!   half a level).
//! - **Every sum is of whole numbers** in `i32`, which has no rounding and no order: the
//!   weights are fixed whole numbers, the rounding is `+ half` and a division of
//!   nonnegative whole numbers, written once in each effect. Each sum's largest value is
//!   given beside it and is below 2^31.
//! - **A pass's two numbers are made whole by a multiplication by a power of two**
//!   (`threshold * 65536.0`, `strength * 65536.0`), which is exact in a float, then `+ 0.5`,
//!   so fused or not it is one value.
//! - **What is written is `f32(k) / 255.0`**: a device stores the nearest level to
//!   `v * 255`, and this is within millionths of `k` however the division is rounded.
//! - **Nothing is blended**: an effect writes its pixel whole, the add done here. No target
//!   is sRGB-encoded by the device and none in this path is a float.
//!
//! The spread back over the frame is by fixed weights too: each written pixel's centre is
//! worked out in 256ths of the glow's pixels, a whole number (for a glow a quarter of the
//! frame each way that is exactly 1, 3, 5 or 7 eighths between two of its pixels; for a
//! frame four does not divide, the nearest 256th), and the four it lies between are
//! weighed by those 256ths.

/// A picture of 8-bit colour: its size and its bytes, four a pixel, rows from the top.
#[derive(Clone, Copy, Debug)]
pub struct Levels<'a> {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// Red, green, blue and alpha of each pixel.
    pub rgba: &'a [u8],
}

impl Levels<'_> {
    /// `one(px)`: the pixel at `x`, `y`, or the nearest edge's for one outside.
    fn at(&self, x: i32, y: i32) -> [i32; 4] {
        let x = x.clamp(0, self.width as i32 - 1) as usize;
        let y = y.clamp(0, self.height as i32 - 1) as usize;
        let at = (y * self.width as usize + x) * 4;
        [0, 1, 2, 3].map(|c| i32::from(self.rgba[at + c]))
    }

    /// `under_one(at)`: the pixel of this picture under pixel `x`, `y` of one `width` by
    /// `height`.
    fn under(&self, x: i32, y: i32, width: u32, height: u32) -> (i32, i32) {
        (x * self.width as i32 / width as i32, y * self.height as i32 / height as i32)
    }
}

/// Runs `pixel` for every pixel of a picture `width` by `height` and keeps what it gives.
fn written(width: u32, height: u32, mut pixel: impl FnMut(i32, i32) -> [i32; 4]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            rgba.extend(pixel(x, y).map(|level| level.clamp(0, 255) as u8));
        }
    }
    rgba
}

/// `bright` into a picture `width` by `height`: what is brighter than `threshold`, as much
/// brighter as the threshold leaves room for, averaged over the pixels of `read` each
/// written pixel covers (up to 4 by 4).
pub fn bright(read: Levels, width: u32, height: u32, threshold: f32) -> Vec<u8> {
    let block = |read: u32, written: u32| (read as i32 / written as i32).clamp(1, 4);
    let block = (block(read.width, width), block(read.height, height));
    let cut = (threshold.clamp(0.0, 1.0) * 65536.0 + 0.5) as i32;
    let room = (block.0 * block.1 * (65536 - cut)).max(1);
    written(width, height, |x, y| {
        let corner = read.under(x, y, width, height);
        let mut sum = [0i32; 3];
        for down in 0..block.1 {
            for across in 0..block.0 {
                let colour = read.at(corner.0 + across, corner.1 + down);
                (0..3).for_each(|c| sum[c] += (colour[c] * 65536 - cut * 255).max(0));
            }
        }
        let [r, g, b] = sum.map(|sum| (sum + room / 2) / room);
        [r, g, b, 255]
    })
}

/// `blur` into a picture `width` by `height`: `read` softened by 1 4 6 4 1 each way.
pub fn blur(read: Levels, width: u32, height: u32) -> Vec<u8> {
    const WEIGHTS: [i32; 5] = [1, 4, 6, 4, 1];
    written(width, height, |x, y| {
        let middle = read.under(x, y, width, height);
        let mut sum = [0i32; 3];
        for (down, tall) in WEIGHTS.iter().enumerate() {
            for (across, wide) in WEIGHTS.iter().enumerate() {
                let colour = read.at(middle.0 + across as i32 - 2, middle.1 + down as i32 - 2);
                (0..3).for_each(|c| sum[c] += colour[c] * wide * tall);
            }
        }
        let [r, g, b] = sum.map(|sum| (sum + 128) / 256);
        [r, g, b, 255]
    })
}

/// `add` into a picture `width` by `height`: `base` with `glow` spread over it by weights
/// in 256ths and added `strength` times.
pub fn add(base: Levels, glow: Levels, width: u32, height: u32, strength: f32) -> Vec<u8> {
    // Where a written pixel's centre is in the glow, in 256ths of its pixels: the pixel
    // below and to the left of it, and how many 256ths past that.
    let place = |at: i32, from: u32, to: u32| {
        let (from, to) = (from as i32, to as i32);
        let (whole, rest) = (at * from / to, at * from % to);
        let p = whole * 256 + (rest * 512 + from * 256 + to) / (to * 2) - 128;
        let low = (p + 256) / 256 - 1;
        (low, p - low * 256)
    };
    const MOST: i32 = 255 * 64 * 65536;
    let times = (strength.clamp(-64.0, 64.0) * 65536.0 + 0.5).floor() as i32;
    written(width, height, |x, y| {
        let under = base.under(x, y, width, height);
        let under = base.at(under.0, under.1);
        let (left, fx) = place(x, glow.width, width);
        let (top, fy) = place(y, glow.height, height);
        let corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| glow.at(left + dx, top + dy));
        let level = |c: usize| {
            let above = corners[0][c] * (256 - fx) + corners[1][c] * fx;
            let below = corners[2][c] * (256 - fx) + corners[3][c] * fx;
            // In 65536ths of a level, then in 64ths, which is exact for weights in eighths.
            let glow = (above * (256 - fy) + below * fy + 512) / 1024;
            let added = (glow.min(MOST / times.abs().max(1) + 1) * times.abs()).min(MOST);
            let total = under[c] * (64 * 65536) + if times < 0 { -added } else { added };
            (total.max(0) + 32 * 65536) / (64 * 65536)
        };
        [level(0), level(1), level(2), under[3]]
    })
}

/// The whole of `[render] bloom` over a picture of the world, `scene`: `bright` at a
/// quarter of its size each way (rounded up), `blur`, and `add` back over it.
pub fn bloom(scene: Levels, threshold: f32, strength: f32) -> Vec<u8> {
    let (width, height) = (scene.width.div_ceil(4).max(1), scene.height.div_ceil(4).max(1));
    let glow = bright(scene, width, height, threshold);
    let soft = blur(Levels { width, height, rgba: &glow }, width, height);
    add(scene, Levels { width, height, rgba: &soft }, scene.width, scene.height, strength)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(width: u32, height: u32, level: u8) -> Vec<u8> {
        [level, level, level, 255].repeat((width * height) as usize)
    }

    #[test]
    fn a_flat_picture_glows_by_what_it_has_over_the_threshold_as_much_as_there_is_room_for() {
        let grey = flat(8, 8, 204);
        let scene = Levels { width: 8, height: 8, rgba: &grey };
        // 204 is 0.8: 0.3 over a threshold of a half, of the half there is room for.
        let glow = bright(scene, 2, 2, 0.5);
        assert_eq!(glow[..4], [153, 153, 153, 255], "0.6 of 255");
        assert_eq!(
            bright(scene, 2, 2, 1.0)[..4],
            [0, 0, 0, 255],
            "nothing is over 1, and nothing divides by 0"
        );
        assert_eq!(bright(scene, 2, 2, 0.0)[..4], [204, 204, 204, 255]);
        // A flat picture softened is itself, and added once to black is itself again.
        let soft = blur(Levels { width: 2, height: 2, rgba: &glow }, 2, 2);
        assert_eq!(soft, glow);
        let black = flat(8, 8, 0);
        let base = Levels { width: 8, height: 8, rgba: &black };
        let glow = Levels { width: 2, height: 2, rgba: &soft };
        assert_eq!(add(base, glow, 8, 8, 1.0), flat(8, 8, 153));
        assert_eq!(add(base, glow, 8, 8, 0.5)[..3], [77, 77, 77], "76.5 rounds up");
        assert_eq!(add(base, glow, 8, 8, 0.0), black);
        assert_eq!(add(scene, glow, 8, 8, -1.0), flat(8, 8, 51), "a strength below 0 takes away");
        assert_eq!(add(scene, glow, 8, 8, 64.0), flat(8, 8, 255), "and the brim is the brim");
        assert_eq!(add(scene, glow, 8, 8, 1.0e9), flat(8, 8, 255));
        assert_eq!(add(scene, glow, 8, 8, -1.0e9), [0, 0, 0, 255].repeat(64));
    }

    #[test]
    fn a_quarter_size_glow_is_spread_by_eighths_and_one_the_frame_s_size_is_read_whole() {
        // Two pixels of glow, 0 and 64, a quarter of an 8 by 1 frame: the frame's pixels
        // are 1, 3, 5 and 7 eighths of the way from one to the other, past the middles.
        let glow = [0, 0, 0, 255, 64, 64, 64, 255];
        let black = flat(8, 1, 0);
        let base = Levels { width: 8, height: 1, rgba: &black };
        let spread = add(base, Levels { width: 2, height: 1, rgba: &glow }, 8, 1, 1.0);
        let reds: Vec<u8> = spread.chunks(4).map(|pixel| pixel[0]).collect();
        assert_eq!(reds, [0, 0, 8, 24, 40, 56, 64, 64]);
        let whole: Vec<u8> = (0..8).flat_map(|x| [x * 9, 0, 0, 255]).collect();
        let same = add(base, Levels { width: 8, height: 1, rgba: &whole }, 8, 1, 1.0);
        assert_eq!(same, whole);
    }

    #[test]
    fn no_sum_passes_what_an_i32_holds_at_the_largest_picture_and_numbers() {
        // All white, the widest frame a device makes, every strength to the clamp: the
        // arithmetic above panics on overflow in a test build.
        let white = flat(16384, 1, 255);
        let scene = Levels { width: 16384, height: 1, rgba: &white };
        for threshold in [0.0, 0.5, 1.0] {
            let glow = bright(scene, 4096, 1, threshold);
            let soft = blur(Levels { width: 4096, height: 1, rgba: &glow }, 4096, 1);
            for strength in [-64.0, -1.0, 0.0, 1.0 / 65536.0, 1.0, 64.0] {
                add(scene, Levels { width: 4096, height: 1, rgba: &soft }, 16384, 1, strength);
                add(scene, scene, 16384, 1, strength);
            }
        }
    }
}
