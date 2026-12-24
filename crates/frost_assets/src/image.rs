//! Decoding the pictures a game names. PNG is the one format.
//!
//! The decoder is here, over `miniz_oxide`'s inflate, and not the `png` crate that
//! writes captured frames: a player ships this to every browser, and the reader of one
//! format's layout is a tenth the size of a general PNG library (the numbers are in
//! `DEPS.md`). It reads every colour type and bit depth of the PNG specification and
//! checks every checksum. It does not read interlaced files, which it refuses by name,
//! and it shows the first frame of an animated one.

/// The longest side of a picture, in pixels: what every graphics backend can hold.
const LONGEST_SIDE: u32 = 8192;
const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The checksum every PNG chunk carries (CRC-32), one byte at a time.
const fn crc_table() -> [u32; 256] {
    let mut table = [0; 256];
    let mut byte = 0;
    while byte < 256 {
        let mut value = byte as u32;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 1 == 1 { 0xedb8_8320 ^ (value >> 1) } else { value >> 1 };
            bit += 1;
        }
        table[byte] = value;
        byte += 1;
    }
    table
}
const CRC: [u32; 256] = crc_table();

fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |sum, byte| CRC[((sum ^ u32::from(*byte)) & 0xff) as usize] ^ (sum >> 8))
}

/// What the header says about the pixels.
struct Layout {
    width: u32,
    height: u32,
    /// Bits in one sample: 1, 2, 4, 8 or 16.
    depth: u8,
    /// The PNG colour type: 0 grey, 2 colour, 3 palette, 4 grey with alpha, 6 colour with
    /// alpha.
    kind: u8,
}

impl Layout {
    fn channels(&self) -> usize {
        match self.kind {
            0 | 3 => 1,
            4 => 2,
            2 => 3,
            _ => 4,
        }
    }

    /// Bytes in one row of samples.
    fn row_bytes(&self) -> usize {
        (self.width as usize * self.channels() * usize::from(self.depth)).div_ceil(8)
    }
}

/// Whether `file` starts as a JPEG file does.
pub fn is_jpeg(file: &[u8]) -> bool {
    file.starts_with(&[0xff, 0xd8, 0xff])
}

/// A PNG file's width and height, from its first 33 bytes alone (the signature and the
/// header chunk, its checksum checked): what can be known of a picture without decoding
/// it. The error says what is wrong, as [`decode`] would.
pub fn size(head: &[u8]) -> Result<(u32, u32), String> {
    if is_jpeg(head) {
        return Err("it is a JPEG picture, and this program was built without their reader (`frost export` gives it to a game that has one)".to_owned());
    }
    let rest = head.strip_prefix(SIGNATURE).ok_or("it is not a PNG file")?;
    let chunk = rest.get(..25).ok_or("the file ends in the middle of its header")?;
    if chunk[..8] != [0, 0, 0, 13, b'I', b'H', b'D', b'R'] {
        return Err("its first chunk is not a PNG header".to_owned());
    }
    if crc(&chunk[4..21]) != u32::from_be_bytes([chunk[21], chunk[22], chunk[23], chunk[24]]) {
        return Err("a checksum inside the file does not match: the file is damaged".to_owned());
    }
    let layout = header(&chunk[8..21])?;
    Ok((layout.width, layout.height))
}

/// Decodes a PNG file into its width, height and RGBA bytes, top row first, with
/// straight alpha and eight bits a channel. The error says what is wrong with the file,
/// as the end of a sentence about it.
pub fn decode(file: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let (layout, data, palette, clear) = unpacked(file)?;
    let (row, rows) = (layout.row_bytes(), layout.height as usize);
    let mut pixels = Vec::with_capacity(layout.width as usize * rows * 4);
    for line in data.chunks_exact(row + 1) {
        rgba(&layout, &line[1..], palette, clear, &mut pixels)?;
    }
    Ok((layout.width, layout.height, pixels))
}

/// A grey PNG file of 8 or 16 bits a sample as its samples, the top row first, each from 0
/// to 65535 (an 8-bit sample times 257): what a ground's heights are read from. The error
/// says what is wrong with the file, as the end of a sentence about it.
pub fn grey(file: &[u8]) -> Result<(u32, u32, Vec<u16>), String> {
    let (layout, data, _, _) = unpacked(file)?;
    if layout.kind != 0 || !matches!(layout.depth, 8 | 16) {
        return Err(format!(
            "it is not a grey picture of 8 or 16 bits a sample (its colour type is {} and its bit depth {}): save it as grey, 16 bits",
            layout.kind, layout.depth
        ));
    }
    let row = layout.row_bytes();
    let mut samples = Vec::with_capacity(layout.width as usize * layout.height as usize);
    for line in data.chunks_exact(row + 1) {
        let line = &line[1..];
        match layout.depth {
            16 => samples.extend(line.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair))),
            _ => samples.extend(line.iter().map(|byte| u16::from(*byte) * 257)),
        }
    }
    Ok((layout.width, layout.height, samples))
}

/// The header, the rows unfiltered (each after its filter byte), the palette and the
/// transparency chunk of a PNG file.
type Unpacked<'a> = (Layout, Vec<u8>, &'a [u8], &'a [u8]);

/// What [`Unpacked`] says, read from `file`.
fn unpacked(file: &[u8]) -> Result<Unpacked<'_>, String> {
    let cut = || "the file ends in the middle of its data".to_owned();
    let mut rest = file.strip_prefix(SIGNATURE).ok_or("it is not a PNG file")?;
    let (mut layout, mut palette, mut clear, mut packed) = (None, &[][..], &[][..], Vec::new());
    loop {
        let (length, after) = rest.split_first_chunk::<4>().ok_or_else(cut)?;
        let length = u32::from_be_bytes(*length) as usize;
        let (body, after) = after.split_at_checked(length + 4).ok_or_else(cut)?;
        let (sum, after) = after.split_first_chunk::<4>().ok_or_else(cut)?;
        if crc(body) != u32::from_be_bytes(*sum) {
            return Err("a checksum inside the file does not match: the file is damaged".to_owned());
        }
        rest = after;
        let (name, data) = body.split_at(4);
        match (name, &layout) {
            (b"IHDR", None) => layout = Some(header(data)?),
            (_, None) => return Err("it does not start with a PNG header".to_owned()),
            (b"PLTE", _) => palette = data,
            (b"tRNS", _) => clear = data,
            (b"IDAT", _) => packed.extend_from_slice(data),
            (b"IEND", _) => break,
            // A chunk whose name starts with a capital must be understood to show the file.
            (name, _) if name[0].is_ascii_uppercase() => {
                return Err(format!("it has a part this engine cannot read (\"{}\")", name.escape_ascii()))
            }
            _ => {}
        }
    }
    let layout = layout.ok_or_else(cut)?;
    let (row, rows) = (layout.row_bytes(), layout.height as usize);
    let damaged = |_| "its pixel data is damaged".to_owned();
    let mut data = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&packed, (row + 1) * rows)
        .map_err(damaged)?;
    if data.len() != (row + 1) * rows {
        return Err("it holds fewer pixels than its header says".to_owned());
    }
    unfilter(&mut data, row, (layout.channels() * usize::from(layout.depth)).div_ceil(8))?;

    Ok((layout, data, palette, clear))
}

fn header(data: &[u8]) -> Result<Layout, String> {
    let &[w0, w1, w2, w3, h0, h1, h2, h3, depth, kind, 0, 0, interlace] = data else {
        return Err("its header is not a PNG header".to_owned());
    };
    let (width, height) = (u32::from_be_bytes([w0, w1, w2, w3]), u32::from_be_bytes([h0, h1, h2, h3]));
    if width == 0 || height == 0 || width > LONGEST_SIDE || height > LONGEST_SIDE {
        return Err(format!("it is {width} by {height} pixels, and a side must be from 1 to {LONGEST_SIDE}"));
    }
    let allowed: &[u8] = match kind {
        0 => &[1, 2, 4, 8, 16],
        3 => &[1, 2, 4, 8],
        2 | 4 | 6 => &[8, 16],
        _ => &[],
    };
    if !allowed.contains(&depth) {
        return Err(format!(
            "its header names a colour type ({kind}) and bit depth ({depth}) PNG does not have"
        ));
    }
    if interlace != 0 {
        return Err(
            "it is interlaced, which this engine does not read; save it without interlacing".to_owned()
        );
    }
    Ok(Layout { width, height, depth, kind })
}

/// Undoes the per-row filters in place. `data` is rows of one filter byte and `row`
/// bytes; `step` is how many bytes back the sample to the left is.
fn unfilter(data: &mut [u8], row: usize, step: usize) -> Result<(), String> {
    let mut above = vec![0; row];
    for line in data.chunks_exact_mut(row + 1) {
        let (filter, line) = line.split_first_mut().expect("a row has its filter byte");
        for at in 0..row {
            let left = if at >= step { line[at - step] } else { 0 };
            let (up, corner) = (above[at], if at >= step { above[at - step] } else { 0 });
            let predicted = match *filter {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => {
                    // Paeth: whichever of the three neighbours is nearest to left + up - corner.
                    let (a, b, c) = (i16::from(left), i16::from(up), i16::from(corner));
                    let (pa, pb, pc) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
                    if pa <= pb && pa <= pc {
                        left
                    } else if pb <= pc {
                        up
                    } else {
                        corner
                    }
                }
                _ => return Err("its pixel data is damaged".to_owned()),
            };
            line[at] = line[at].wrapping_add(predicted);
        }
        above.copy_from_slice(line);
    }
    Ok(())
}

/// Appends one row of samples to `out` as RGBA. `palette` is the PLTE chunk and `clear`
/// the tRNS chunk: alpha for each palette entry, or the one colour that is transparent.
fn rgba(layout: &Layout, line: &[u8], palette: &[u8], clear: &[u8], out: &mut Vec<u8>) -> Result<(), String> {
    let depth = usize::from(layout.depth);
    // One sample as the file holds it: up to 16 bits.
    let sample = |at: usize| -> u16 {
        match depth {
            16 => u16::from_be_bytes([line[at * 2], line[at * 2 + 1]]),
            8 => u16::from(line[at]),
            _ => u16::from(line[at * depth / 8] >> (8 - depth - at * depth % 8)) & ((1 << depth) - 1),
        }
    };
    // A sample as eight bits: the top byte of 16, and fewer bits spread over 0 to 255.
    let eight = |value: u16| -> u8 {
        match depth {
            16 => (value >> 8) as u8,
            8 => value as u8,
            _ => (u32::from(value) * 255 / ((1 << depth) - 1)) as u8,
        }
    };
    let transparent = |values: &[u16]| {
        clear.len() == values.len() * 2
            && values
                .iter()
                .zip(clear.as_chunks::<2>().0)
                .all(|(value, key)| *value == u16::from_be_bytes(*key))
    };
    for x in 0..layout.width as usize {
        let pixel = match layout.kind {
            0 => {
                let grey = sample(x);
                [eight(grey), eight(grey), eight(grey), if transparent(&[grey]) { 0 } else { 255 }]
            }
            2 => {
                let colour = [sample(x * 3), sample(x * 3 + 1), sample(x * 3 + 2)];
                let alpha = if transparent(&colour) { 0 } else { 255 };
                [eight(colour[0]), eight(colour[1]), eight(colour[2]), alpha]
            }
            3 => {
                let entry = usize::from(sample(x));
                let colour = palette.get(entry * 3..entry * 3 + 3);
                let colour = colour.ok_or("a pixel names a colour its palette does not have")?;
                [colour[0], colour[1], colour[2], clear.get(entry).copied().unwrap_or(255)]
            }
            4 => {
                let grey = eight(sample(x * 2));
                [grey, grey, grey, eight(sample(x * 2 + 1))]
            }
            _ => [0, 1, 2, 3].map(|channel| eight(sample(x * 4 + channel))),
        };
        out.extend_from_slice(&pixel);
    }
    Ok(())
}

/// Writes RGBA bytes (`width` by `height`, eight bits a channel, the top row first) as a
/// PNG file, for the cook: each row filtered by whichever of the five filters leaves the
/// smallest sum of its bytes taken as signed (the usual guess, the same on every machine),
/// then deflated by `miniz_oxide` at level 9. The same pixels give the same bytes. With
/// the `png` feature (the reader's), so a shipped player can write its own picture.
#[cfg(feature = "png")]
pub fn encode(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let row = width as usize * 4;
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    let blank = vec![0u8; row];
    let mut candidate = vec![0u8; row];
    let mut best = vec![0u8; row];
    for y in 0..height as usize {
        let line = &rgba[y * row..(y + 1) * row];
        let above = if y == 0 { &blank[..] } else { &rgba[(y - 1) * row..y * row] };
        let mut chosen = (u64::MAX, 0u8);
        for filter in 0..5u8 {
            for at in 0..row {
                let (a, b) = (if at >= 4 { line[at - 4] } else { 0 }, above[at]);
                let c = if at >= 4 { above[at - 4] } else { 0 };
                let predicted = match filter {
                    0 => 0,
                    1 => a,
                    2 => b,
                    3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                    _ => paeth(a, b, c),
                };
                candidate[at] = line[at].wrapping_sub(predicted);
            }
            let cost: u64 = candidate.iter().map(|byte| u64::from((*byte as i8).unsigned_abs())).sum();
            if cost < chosen.0 {
                chosen = (cost, filter);
                best.copy_from_slice(&candidate);
            }
        }
        raw.push(chosen.1);
        raw.extend_from_slice(&best);
    }
    let packed = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 9);
    let mut file = SIGNATURE.to_vec();
    let mut chunk = |kind: &[u8; 4], body: &[u8]| {
        file.extend((body.len() as u32).to_be_bytes());
        let start = file.len();
        file.extend(kind);
        file.extend(body);
        let sum = crc(&file[start..]);
        file.extend(sum.to_be_bytes());
    };
    let mut header = Vec::with_capacity(13);
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    header.extend([8, 6, 0, 0, 0]);
    chunk(b"IHDR", &header);
    chunk(b"IDAT", &packed);
    chunk(b"IEND", &[]);
    file
}

/// The Paeth predictor, as the PNG specification writes it.
#[cfg(feature = "png")]
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (a16, b16, c16) = (i16::from(a), i16::from(b), i16::from(c));
    let p = a16 + b16 - c16;
    let (pa, pb, pc) = ((p - a16).abs(), (p - b16).abs(), (p - c16).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(width: u32, height: u32, color: png::ColorType, depth: png::BitDepth, data: &[u8]) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, width, height);
        encoder.set_color(color);
        encoder.set_depth(depth);
        if color == png::ColorType::Indexed {
            encoder.set_palette(vec![0xf2, 0x36, 0x4b, 0xd9, 0xb9, 0x8a]);
            encoder.set_trns(vec![255, 0]);
        }
        encoder.write_header().unwrap().write_image_data(data).unwrap();
        file
    }

    #[test]
    fn every_colour_type_comes_out_as_rgba_with_the_top_row_first() {
        use png::{BitDepth::*, ColorType::*};
        let rgba = [1, 2, 3, 4, 5, 6, 7, 8];
        assert_eq!(decode(&encoded(1, 2, Rgba, Eight, &rgba)), Ok((1, 2, rgba.to_vec())));
        assert_eq!(
            decode(&encoded(2, 1, Rgb, Eight, &[1, 2, 3, 4, 5, 6])).unwrap().2,
            [1, 2, 3, 255, 4, 5, 6, 255]
        );
        assert_eq!(
            decode(&encoded(2, 1, Grayscale, Eight, &[9, 200])).unwrap().2,
            [9, 9, 9, 255, 200, 200, 200, 255]
        );
        assert_eq!(decode(&encoded(1, 1, GrayscaleAlpha, Eight, &[9, 7])).unwrap().2, [9, 9, 9, 7]);
        // A palette with a transparent entry, and 16 bits a channel cut to 8.
        assert_eq!(
            decode(&encoded(2, 1, Indexed, Eight, &[0, 1])).unwrap().2,
            [0xf2, 0x36, 0x4b, 255, 0xd9, 0xb9, 0x8a, 0]
        );
        assert_eq!(
            decode(&encoded(1, 1, Rgb, Sixteen, &[0xab, 0, 0xcd, 0, 0xef, 0])).unwrap().2,
            [0xab, 0xcd, 0xef, 255]
        );
    }

    #[test]
    fn few_bits_a_pixel_and_every_row_filter_decode_to_what_was_encoded() {
        use png::{BitDepth::*, ColorType::*};
        // Two bits a pixel: 0, 1, 2, 3 spread over black to white. One bit: a palette.
        assert_eq!(
            decode(&encoded(4, 1, Grayscale, Two, &[0b00_01_10_11])).unwrap().2,
            [0, 0, 0, 255, 85, 85, 85, 255, 170, 170, 170, 255, 255, 255, 255, 255]
        );
        assert_eq!(
            decode(&encoded(3, 2, Indexed, One, &[0b010_00000, 0b101_00000])).unwrap().2[..12],
            [0xf2, 0x36, 0x4b, 255, 0xd9, 0xb9, 0x8a, 0, 0xf2, 0x36, 0x4b, 255]
        );
        // A picture with gradients and noise, so the encoder's filters all have work.
        let (width, height) = (37u32, 29u32);
        let pixels: Vec<u8> = (0..width * height * 4)
            .map(|at| ((at * 7 + (at / 4 % width) * (at / 4 / width) + (at * at / 97)) % 256) as u8)
            .collect();
        for filter in [
            png::Filter::NoFilter,
            png::Filter::Sub,
            png::Filter::Up,
            png::Filter::Avg,
            png::Filter::Paeth,
            png::Filter::Adaptive,
        ] {
            let mut file = Vec::new();
            let mut encoder = png::Encoder::new(&mut file, width, height);
            encoder.set_color(Rgba);
            encoder.set_filter(filter);
            encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
            assert_eq!(decode(&file), Ok((width, height, pixels.clone())), "{filter:?}");
        }
    }

    #[test]
    fn a_file_that_cannot_be_shown_says_why() {
        assert_eq!(decode(b"GIF89a").unwrap_err(), "it is not a PNG file");
        assert_eq!(decode(&[]).unwrap_err(), "it is not a PNG file");
        let whole = encoded(4, 4, png::ColorType::Rgba, png::BitDepth::Eight, &[7; 64]);
        assert_eq!(
            decode(&whole[..whole.len() - 20]).unwrap_err(),
            "the file ends in the middle of its data"
        );
        let mut flipped = whole.clone();
        flipped[40] ^= 1;
        assert!(decode(&flipped).unwrap_err().contains("checksum"), "{:?}", decode(&flipped));
        // The header says interlaced: byte 28 of the file, with the checksum made to match.
        let mut interlaced = whole.clone();
        interlaced[28] = 1;
        let sum = crc(&interlaced[12..29]).to_be_bytes();
        interlaced[29..33].copy_from_slice(&sum);
        assert!(decode(&interlaced).unwrap_err().starts_with("it is interlaced"));
        // No file is taken on its word about its size.
        let mut huge = whole;
        huge[16..20].copy_from_slice(&100_000u32.to_be_bytes());
        let sum = crc(&huge[12..29]).to_be_bytes();
        huge[29..33].copy_from_slice(&sum);
        assert!(decode(&huge).unwrap_err().starts_with("it is 100000 by 4 pixels"));
    }

    #[test]
    fn the_checksum_is_crc_32() {
        assert_eq!(crc(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc(b"IEND"), 0xae42_6082);
    }

    #[cfg(feature = "png")]
    #[test]
    fn what_the_cook_writes_reads_back_as_it_was_and_the_same_every_time() {
        // Rows that suit each filter: flat, a ramp across, a ramp down, noise.
        let (width, height) = (37u32, 9u32);
        let rgba: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width).flat_map(move |x| match y % 4 {
                    0 => [10, 20, 30, 255],
                    1 => [x as u8 * 6, 0, 0, 255],
                    2 => [0, y as u8 * 20, x as u8, 128],
                    _ => [(x * 31 + y * 17) as u8, (x * x) as u8, (y * x * 7) as u8, (x * 3) as u8],
                })
            })
            .collect();
        let file = encode(width, height, &rgba);
        assert_eq!(decode(&file), Ok((width, height, rgba.clone())));
        assert_eq!(file, encode(width, height, &rgba), "the same bytes every time");
    }
}
