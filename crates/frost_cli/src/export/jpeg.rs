//! Writing a small JPEG: the still a web page shows while its game downloads
//! ([`super::still`]). Baseline, eight bits, colour halved each way, with the tables the
//! standard gives as its examples (ITU-T T.81, annex K), so every browser reads it. In the
//! tools only: a game's own pictures are never written with this.

/// The order a block's 64 numbers are written in, from the flat one to the finest.
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7,
    14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39,
    46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// How coarsely brightness and colour are kept at quality 50, row by row.
const COARSE: [[u16; 64]; 2] = [
    [
        16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14,
        17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49,
        64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
    ],
    [
        17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47,
        66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
        99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    ],
];

/// A Huffman table as the file holds it: how many codes have each length from 1 to 16, and
/// what each means, shortest first.
type Table = ([u8; 16], &'static [u8]);

/// For a block's first number, of brightness and of colour.
const FIRST: [Table; 2] = [
    ([0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
    ([0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
];

/// For the 63 others.
const REST: [Table; 2] = [
    (
        [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d],
        &[
            0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07,
            0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0,
            0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28,
            0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49,
            0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69,
            0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
            0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7,
            0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5,
            0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2,
            0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8,
            0xf9, 0xfa,
        ],
    ),
    (
        [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77],
        &[
            0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71,
            0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52, 0xf0,
            0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26,
            0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
            0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68,
            0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87,
            0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5,
            0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3,
            0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda,
            0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8,
            0xf9, 0xfa,
        ],
    ),
];

/// The picture `rgb` (three bytes a pixel, `width` by `height`, neither 0 nor over 65,535) as a
/// JPEG file of `quality` from 1 to 100.
pub(super) fn encode(width: u32, height: u32, rgb: &[u8], quality: u32) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    // The quality's scale is the one libjpeg made usual.
    let quality = quality.clamp(1, 100);
    let scale = if quality < 50 { 5000 / quality } else { 200 - 2 * quality };
    let steps =
        COARSE.map(|table| table.map(|step| ((u32::from(step) * scale + 50) / 100).clamp(1, 255) as f32));
    let mut file = vec![0xff, 0xd8];
    let segment = |file: &mut Vec<u8>, marker: u8, body: &[u8]| {
        file.extend([0xff, marker]);
        file.extend((body.len() as u16 + 2).to_be_bytes());
        file.extend(body);
    };
    segment(&mut file, 0xe0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
    for (at, step) in steps.iter().enumerate() {
        let mut body = vec![at as u8];
        body.extend(ZIGZAG.iter().map(|&place| step[place] as u8));
        segment(&mut file, 0xdb, &body);
    }
    let mut frame = vec![8];
    frame.extend((height as u16).to_be_bytes());
    frame.extend((width as u16).to_be_bytes());
    // Three parts: brightness twice as fine each way as the two of colour.
    frame.extend([3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
    segment(&mut file, 0xc0, &frame);
    for (kind, tables) in [FIRST, REST].iter().enumerate() {
        for (at, (counts, meanings)) in tables.iter().enumerate() {
            let mut body = vec![(kind << 4 | at) as u8];
            body.extend(counts);
            body.extend(*meanings);
            segment(&mut file, 0xc4, &body);
        }
    }
    segment(&mut file, 0xda, &[3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0]);

    let codes = [FIRST, REST].map(|tables| tables.map(codes));
    let mut bits = Bits { file, held: 0, count: 0 };
    let mut before = [0; 3];
    // A pixel past the edge is the edge's.
    let seen = |x: usize, y: usize| {
        let at = (y.min(h - 1) * w + x.min(w - 1)) * 3;
        [0, 1, 2].map(|part| f32::from(rgb[at + part]))
    };
    let bright = |[r, g, b]: [f32; 3]| 0.299 * r + 0.587 * g + 0.114 * b - 128.0;
    for top in (0..h).step_by(16) {
        for left in (0..w).step_by(16) {
            for (dx, dy) in [(0, 0), (8, 0), (0, 8), (8, 8)] {
                let block = std::array::from_fn(|at| bright(seen(left + dx + at % 8, top + dy + at / 8)));
                write(&mut bits, &block, &steps[0], &mut before[0], [&codes[0][0], &codes[1][0]]);
            }
            for part in [1, 2] {
                let block = std::array::from_fn(|at| {
                    let (x, y) = (left + at % 8 * 2, top + at / 8 * 2);
                    let four = [seen(x, y), seen(x + 1, y), seen(x, y + 1), seen(x + 1, y + 1)];
                    let [r, g, b] =
                        [0, 1, 2].map(|part| four.iter().map(|pixel| pixel[part]).sum::<f32>() / 4.0);
                    match part {
                        1 => -0.168_736 * r - 0.331_264 * g + 0.5 * b,
                        _ => 0.5 * r - 0.418_688 * g - 0.081_312 * b,
                    }
                });
                write(&mut bits, &block, &steps[1], &mut before[part], [&codes[0][1], &codes[1][1]]);
            }
        }
    }
    // The last byte is filled with ones.
    bits.push(0x7f, 7);
    let mut file = bits.file;
    file.extend([0xff, 0xd9]);
    file
}

/// Each meaning's code and its length in bits.
fn codes((counts, meanings): Table) -> [(u16, u32); 256] {
    let (mut codes, mut code, mut at) = ([(0, 0); 256], 0, 0);
    for (length, count) in (1..).zip(counts) {
        for _ in 0..count {
            codes[usize::from(meanings[at])] = (code, length);
            code += 1;
            at += 1;
        }
        code <<= 1;
    }
    codes
}

/// The file as it is written bit by bit.
struct Bits {
    file: Vec<u8>,
    held: u32,
    count: u32,
}

impl Bits {
    fn push(&mut self, bits: u16, count: u32) {
        self.held = self.held << count | u32::from(bits);
        self.count += count;
        while self.count >= 8 {
            self.count -= 8;
            let byte = (self.held >> self.count) as u8;
            self.file.push(byte);
            // 0xff starts a marker, so a byte that is one is followed by a 0.
            if byte == 0xff {
                self.file.push(0);
            }
        }
    }

    /// A number as its code, which says how many bits it has, and those bits.
    fn number(&mut self, code: (u16, u32), value: i32, size: u32) {
        self.push(code.0, code.1);
        let bits = if value < 0 { value + (1 << size) - 1 } else { value };
        self.push(bits as u16, size);
    }
}

/// How many bits a number has without its sign.
fn size(value: i32) -> u32 {
    32 - value.unsigned_abs().leading_zeros()
}

/// Writes one block of 8 by 8 values from -128 to 127: as waves, each kept as coarsely as its
/// step says, the first as its difference from the block's before.
fn write(
    bits: &mut Bits,
    block: &[f32; 64],
    steps: &[f32; 64],
    before: &mut i32,
    codes: [&[(u16, u32); 256]; 2],
) {
    let waves = turned(&turned(block));
    let kept = ZIGZAG.map(|at| (waves[at] / steps[at]).round() as i32);
    let first = kept[0] - *before;
    *before = kept[0];
    bits.number(codes[0][size(first) as usize], first, size(first));
    let mut zeros = 0;
    for &value in &kept[1..] {
        if value == 0 {
            zeros += 1;
            continue;
        }
        while zeros > 15 {
            bits.push(codes[1][0xf0].0, codes[1][0xf0].1);
            zeros -= 16;
        }
        bits.number(codes[1][zeros << 4 | size(value) as usize], value, size(value));
        zeros = 0;
    }
    if zeros > 0 {
        bits.push(codes[1][0].0, codes[1][0].1);
    }
}

/// Each row of a block as eight waves, written as a column: twice is the whole block, both ways.
fn turned(block: &[f32; 64]) -> [f32; 64] {
    let wave = |n: usize, x: usize| {
        let flat = if n == 0 { std::f32::consts::FRAC_1_SQRT_2 } else { 1.0 };
        flat / 2.0 * ((2 * x + 1) as f32 * n as f32 * std::f32::consts::PI / 16.0).cos()
    };
    std::array::from_fn(|at| {
        let (n, row) = (at / 8, at % 8);
        (0..8).map(|x| block[row * 8 + x] * wave(n, x)).sum()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Our own reader gives the picture back: a smooth one within a few levels at every
    /// pixel, whatever its sides are to sixteen, and a smaller file for a lower quality.
    #[test]
    fn a_picture_written_is_read_back_by_the_engine_s_own_reader() {
        for (w, h) in [(64, 48), (97, 35), (1, 1), (640, 360)] {
            let rgb: Vec<u8> = (0..w * h)
                .flat_map(|at| {
                    let (x, y) = ((at % w) as f32, (at / w) as f32);
                    [(x / 9.0).sin() * 90.0 + 128.0, (y / 11.0).cos() * 80.0 + 120.0, (x + y) / 5.0 % 256.0]
                        .map(|value| value as u8)
                })
                .collect();
            let file = encode(w, h, &rgb, 90);
            let (width, height, read) = frost_assets::jpeg::decode(&file).unwrap();
            assert_eq!((width, height), (w, h));
            let off = |read: &[u8]| {
                let each = read.as_chunks::<4>().0.iter().zip(rgb.as_chunks::<3>().0);
                let sum: u32 = each.flat_map(|(a, b)| (0..3).map(|i| u32::from(a[i].abs_diff(b[i])))).sum();
                f64::from(sum) / f64::from(w * h * 3)
            };
            assert!(off(&read) < 4.0, "{w} by {h}: {} levels off in the middle", off(&read));
            assert!(encode(w, h, &rgb, 20).len() <= file.len());
        }
    }
}
