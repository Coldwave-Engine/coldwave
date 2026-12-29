//! A film frame from its moments: each picture added in linear light (a 256-entry table
//! from sRGB), the sum divided by their count and turned back to sRGB with a dither of a
//! quarter of a step (eight 8-bit moments carry eleven bits, and the dither keeps a dark
//! sky from banding), then the bars and the fade. One moment is the picture as drawn.
//! The work is split by rows over the machine's threads.

use std::sync::OnceLock;

/// What is drawn over one finished frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overlaid {
    /// Bars to this shape (width over height), 0 for none.
    pub letterbox: f64,
    /// How much of the picture shows, 0 (black) to 1.
    pub light: f32,
}

/// The moments of one film frame, added up.
#[derive(Debug)]
pub struct Sum {
    width: u32,
    height: u32,
    sums: Vec<f32>,
    count: u32,
    /// The one moment as drawn, while there is only one.
    first: Vec<u8>,
}

/// sRGB's eight bits to linear light.
fn linear() -> &'static [f32; 256] {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| std::array::from_fn(|byte| frost_core::linear_of(byte as u8)))
}

/// How many steps of linear light [`encoded`] knows.
const STEPS: usize = 65536;

/// Linear light, `STEPS` steps from 0 to 1, as sRGB from 0 to 255.
fn encoded() -> &'static [f32] {
    static TABLE: OnceLock<Vec<f32>> = OnceLock::new();
    TABLE.get_or_init(|| {
        (0..STEPS)
            .map(|step| {
                let v = step as f64 / (STEPS - 1) as f64;
                let s = if v <= 0.003_130_8 {
                    v * 12.92
                } else {
                    1.055 * frost_core::math::pow(v, 1.0 / 2.4) - 0.055
                };
                (s * 255.0) as f32
            })
            .collect()
    })
}

/// A number from -0.25 to 0.25 for each pixel and frame, the same every run.
fn dither(x: u32, y: u32, frame: u32) -> f32 {
    let mut h = x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841) ^ frame.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65536.0 * 0.5 - 0.25
}

fn threads() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8)
}

impl Sum {
    /// No moments yet of a frame `width` by `height`.
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, sums: Vec::new(), count: 0, first: Vec::new() }
    }

    /// How many moments are in it.
    pub fn count(&self) -> u32 {
        self.count
    }

    /// Adds one moment, RGBA as drawn, the top row first.
    pub fn add(&mut self, rgba: &[u8]) {
        let pixels = (self.width * self.height) as usize;
        debug_assert_eq!(rgba.len(), pixels * 4);
        self.count += 1;
        if self.count == 1 {
            self.first.clear();
            self.first.extend_from_slice(rgba);
            return;
        }
        let table = linear();
        if self.count == 2 {
            self.sums.clear();
            self.sums.resize(pixels * 3, 0.0);
            add_rows(&mut self.sums, &self.first, table);
        }
        add_rows(&mut self.sums, rgba, table);
    }

    /// The frame, eight-bit RGB the top row first, and empty again for the next.
    pub fn finish(&mut self, frame: u32, over: Overlaid) -> Vec<u8> {
        let (width, height) = (self.width as usize, self.height as usize);
        let mut out = vec![0u8; width * height * 3];
        let count = self.count.max(1);
        self.count = 0;
        // The rows the bars leave.
        let (top, bottom) = match over.letterbox {
            shape if shape > 0.0 && (width as f64 / height as f64) < shape => {
                let tall = (width as f64 / shape).round() as usize;
                let top = (height - tall.min(height)) / 2;
                (top, top + tall.min(height))
            }
            _ => (0, height),
        };
        let rows = height.div_ceil(threads());
        let (first, sums, light) = (&self.first, &self.sums, over.light);
        std::thread::scope(|scope| {
            for (chunk, band) in out.chunks_mut(rows * width * 3).enumerate() {
                scope.spawn(move || {
                    let table = encoded();
                    let scale = (STEPS - 1) as f32 / count as f32;
                    for (i, pixel) in band.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                        let at = chunk * rows * width + i;
                        let (x, y) = ((at % width) as u32, at / width);
                        if y < top || y >= bottom {
                            continue;
                        }
                        if count == 1 && light >= 1.0 {
                            pixel.copy_from_slice(&first[at * 4..at * 4 + 3]);
                            continue;
                        }
                        for c in 0..3 {
                            let sum = if count == 1 {
                                linear()[first[at * 4 + c] as usize]
                            } else {
                                sums[at * 3 + c]
                            };
                            let step = ((sum * scale * light) as usize).min(STEPS - 1);
                            let value = table[step] + dither(x, y as u32, frame);
                            pixel[c] = value.round().clamp(0.0, 255.0) as u8;
                        }
                    }
                });
            }
        });
        out
    }
}

/// Adds `rgba`'s pixels, in linear light, to `sums`, three a pixel.
fn add_rows(sums: &mut [f32], rgba: &[u8], table: &[f32; 256]) {
    let pixels = sums.len() / 3;
    let per = pixels.div_ceil(threads()).max(1);
    std::thread::scope(|scope| {
        for (chunk, band) in sums.chunks_mut(per * 3).enumerate() {
            let from = &rgba[chunk * per * 4..];
            scope.spawn(move || {
                for (sum, pixel) in band.as_chunks_mut::<3>().0.iter_mut().zip(from.as_chunks::<4>().0) {
                    sum[0] += table[pixel[0] as usize];
                    sum[1] += table[pixel[1] as usize];
                    sum[2] += table[pixel[2] as usize];
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{Overlaid, Sum};

    const PLAIN: Overlaid = Overlaid { letterbox: 0.0, light: 1.0 };

    /// One moment is the picture as drawn, to the byte; eight of the same picture are too.
    #[test]
    fn the_same_moments_give_the_picture_back() {
        let rgba: Vec<u8> = (0..64u32 * 4).map(|i| (i * 37 % 256) as u8).collect();
        let rgb: Vec<u8> = rgba.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        let mut one = Sum::new(8, 8);
        one.add(&rgba);
        assert_eq!(one.finish(0, PLAIN), rgb);
        let mut eight = Sum::new(8, 8);
        (0..8).for_each(|_| eight.add(&rgba));
        assert_eq!(eight.finish(0, PLAIN), rgb);
    }

    /// Black and white make the middle of linear light, not of sRGB's numbers (188, not
    /// 128); bars are black; a fade to nothing is black.
    #[test]
    fn moments_are_added_in_linear_light() {
        let mut sum = Sum::new(4, 4);
        sum.add(&[0; 64]);
        sum.add(&[255; 64]);
        let mid = sum.finish(0, PLAIN);
        assert!(mid.iter().all(|v| (187..=189).contains(v)), "{mid:?}");
        sum.add(&[255; 64]);
        let barred = sum.finish(0, Overlaid { letterbox: 2.0, light: 1.0 });
        assert_eq!(&barred[..12], &[0; 12], "the top row is a bar");
        assert_eq!(&barred[24..36], &[255; 12], "a middle row is the picture");
        sum.add(&[255; 64]);
        assert!(sum.finish(0, Overlaid { letterbox: 0.0, light: 0.0 }).iter().all(|v| *v == 0));
    }
}
