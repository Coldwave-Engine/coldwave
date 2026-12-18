//! Writing a frame as a PNG file: what `frost run --shot`, `--frames`, the shots `frost check
//! --shots --write-shots` keeps and the protocol's `frame.capture` all hand out.
//!
//! A frame of at most 256 colours is written with a palette: one byte a pixel instead of
//! four, the colours listed once, their alpha in a `tRNS` chunk when any is not opaque.
//! Every pixel is the one drawn; nothing is rounded or merged. That is most of a 2D
//! game's frames (pixel art, flat colours, text): 48 of the fixtures' 61 shots, and the
//! 61 together went from 648,555 bytes to 466,920. A frame of more colours is written as
//! it always was, eight bits a channel with alpha, byte for byte the same file.
//!
//! The rule is the one the maintainers' own asset tool uses for its indexed PNGs, ported here
//! rather than taken as a dependency: the same palette in first-seen order, the
//! strongest zlib level, and no row filter, since filters predict smooth colour and
//! palette indices are not colour. The same pixels give the same bytes every time: the
//! palette's order is the order colours first appear in, top row first.

/// The most colours a palette holds with one byte a pixel.
const PALETTE: usize = 256;

/// Frames of fewer pixels than this (256 by 256) are written both ways, and the
/// smaller file kept.
const BOTH_BELOW: usize = 256 * 256;

/// The frame `rgba` (`width` × `height`, four bytes a pixel, the top row first) as a PNG
/// file holding exactly those pixels.
pub(crate) fn encode(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    debug_assert_eq!(rgba.len(), width as usize * height as usize * 4);
    let Some((colours, indices)) = palette(rgba) else {
        return truecolour(width, height, rgba);
    };
    let indexed = indexed(width, height, &colours, &indices);
    // A palette costs up to a kilobyte of its own, which a small frame of a pattern that
    // repeats can lose to a truecolour file: below this size both are written and the
    // smaller kept, as that tool keeps it. Above it the palette is kept: it was smaller
    // for every one of the fixtures' shots, by 46% on the whole, and a frame for a
    // live view is not encoded twice.
    if indices.len() < BOTH_BELOW {
        let truecolour = truecolour(width, height, rgba);
        if truecolour.len() < indexed.len() {
            return truecolour;
        }
    }
    indexed
}

/// The frame's colours in the order they first appear and each pixel's place among
/// them, or nothing when it has more than [`PALETTE`] colours.
///
/// The colours seen are kept in a table of four times as many places as a palette has,
/// each colour at the place its bits hash to or the next free one after: a frame has
/// hundreds of thousands of pixels and this is asked of each, so it is a few
/// multiplications and no general map.
fn palette(rgba: &[u8]) -> Option<(Vec<[u8; 4]>, Vec<u8>)> {
    const PLACES: usize = PALETTE * 4;
    // A place holds the colour and its slot in the palette plus one; 0 is empty.
    let mut places = [(0u32, 0u16); PLACES];
    let mut colours: Vec<[u8; 4]> = Vec::new();
    let mut indices = Vec::with_capacity(rgba.len() / 4);
    let mut last: Option<(u32, u8)> = None;
    for pixel in rgba.as_chunks::<4>().0 {
        let colour = u32::from_le_bytes(*pixel);
        // Neighbours are most often one colour: the table is asked only when it changes.
        let slot = match last {
            Some((same, slot)) if same == colour => slot,
            _ => {
                let mut at = (colour.wrapping_mul(0x9e37_79b1) >> 22) as usize % PLACES;
                loop {
                    match places[at] {
                        (held, slot) if slot != 0 && held == colour => break (slot - 1) as u8,
                        (_, 0) if colours.len() == PALETTE => return None,
                        (_, 0) => {
                            places[at] = (colour, colours.len() as u16 + 1);
                            colours.push(*pixel);
                            break (colours.len() - 1) as u8;
                        }
                        _ => at = (at + 1) % PLACES,
                    }
                }
            }
        };
        last = Some((colour, slot));
        indices.push(slot);
    }
    Some((colours, indices))
}

fn indexed(width: u32, height: u32, colours: &[[u8; 4]], indices: &[u8]) -> Vec<u8> {
    let rgb: Vec<u8> = colours.iter().flat_map(|colour| [colour[0], colour[1], colour[2]]).collect();
    // Alpha for each entry, up to the last that is not opaque: those after it are 255.
    let mut alpha: Vec<u8> = colours.iter().map(|colour| colour[3]).collect();
    while alpha.last() == Some(&255) {
        alpha.pop();
    }
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_palette(rgb);
    if !alpha.is_empty() {
        encoder.set_trns(alpha);
    }
    encoder.set_compression(png::Compression::High);
    encoder.set_filter(png::Filter::NoFilter);
    let written = encoder.write_header().and_then(|mut writer| writer.write_image_data(indices));
    written.expect("writing a PNG into memory fails only if the size and the data disagree");
    file
}

/// `rgba` as a PNG written fast rather than small: every pixel as it is, with no palette
/// looked for, each byte told from those to its left, above and above-left (the Paeth
/// filter), and the quickest deflate. The same pixels as [`encode`] gives, in a file a
/// tenth to a fifth larger, written 25 to 35 times faster (a 2D game's frame at 1434 by 660:
/// 2.7 ms in place of 98). For a picture that is shown and thrown away:
/// `frame.capture {fast: true}`. With the Sub filter it was as fast and twice as large,
/// which cost a page that reads the picture as text more than it saved.
pub(crate) fn encode_fast(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    debug_assert_eq!(rgba.len(), width as usize * height as usize * 4);
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    encoder.set_filter(png::Filter::Paeth);
    let written = encoder.write_header().and_then(|mut writer| writer.write_image_data(rgba));
    written.expect("writing a PNG into memory fails only if the size and the data disagree");
    file
}

fn truecolour(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let written = encoder.write_header().and_then(|mut writer| writer.write_image_data(rgba));
    written.expect("writing a PNG into memory fails only if the size and the data disagree");
    file
}

/// What `frost`'s own writer makes of a PNG file's pixels, when that is smaller than the
/// file: its size, and whether it is written with a palette. Nothing when the file is
/// not a picture this engine reads, or is no larger. For `frost check --costs`.
#[cfg(feature = "render")]
pub fn smaller_png(file: &[u8]) -> Option<(usize, bool)> {
    let (width, height, rgba) = frost_assets::image::decode(file).ok()?;
    let written = encode(width, height, &rgba);
    (written.len() < file.len()).then_some((written.len(), written[25] == 3))
}

/// The keyword of the `tEXt` chunk a picture says what made it in: the project's tuning
/// values that were not the project's own when it was drawn, `NAME=VALUE` each, a space
/// between ([`Session::off_default`](crate::Session::off_default)).
pub const SET: &str = "frost set";

/// The PNG `file` with a `tEXt` chunk of `keyword` and `text` just before its end, where
/// every reader of PNG skips what it does not know; `file` itself when `text` is empty, so
/// a picture of the project as written is the same bytes as ever. The text goes wherever
/// the picture is copied, as a record beside it would not.
pub fn with_text(file: Vec<u8>, keyword: &str, text: &str) -> Vec<u8> {
    let Some(end) = file.len().checked_sub(12).filter(|end| &file[end + 4..end + 8] == b"IEND") else {
        return file;
    };
    if text.is_empty() {
        return file;
    }
    let body: Vec<u8> = [keyword.as_bytes(), &[0], text.as_bytes()].concat();
    let mut chunk = (body.len() as u32).to_be_bytes().to_vec();
    let kind_and_body = [&b"tEXt"[..], &body].concat();
    chunk.extend_from_slice(&kind_and_body);
    chunk.extend_from_slice(&crc32(&kind_and_body).to_be_bytes());
    let mut out = file;
    out.splice(end..end, chunk);
    out
}

/// The text of the PNG `file`'s `tEXt` chunk of `keyword`, if it has one.
pub fn text_of(file: &[u8], keyword: &str) -> Option<String> {
    let mut at = 8;
    while at + 12 <= file.len() {
        let long = u32::from_be_bytes(file[at..at + 4].try_into().ok()?) as usize;
        let body = file.get(at + 8..at + 8 + long)?;
        if &file[at + 4..at + 8] == b"tEXt" {
            if let Some(text) = body.strip_prefix(keyword.as_bytes()).and_then(|rest| rest.strip_prefix(&[0]))
            {
                return Some(String::from_utf8_lossy(text).into_owned());
            }
        }
        at += 12 + long;
    }
    None
}

/// The CRC a PNG chunk ends with (ISO 3309), a bit at a time: chunks of text are short.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

#[cfg(all(test, feature = "render"))]
mod tests {
    use super::*;
    use frost_assets::image::decode;

    /// A frame of exactly `colours` colours (up to 65,536), some see-through, in a
    /// pattern that repeats every few pixels.
    fn frame(width: u32, height: u32, colours: u32) -> Vec<u8> {
        (0..width * height)
            .flat_map(|at| {
                let pick = (at * 7) % colours;
                let alpha = if pick.is_multiple_of(5) { 0 } else { 255 - (pick % 3) as u8 * 60 };
                [pick as u8, (pick >> 8) as u8 ^ 0x5a, (pick * 13) as u8, alpha]
            })
            .collect()
    }

    #[test]
    fn a_frame_of_few_colours_reads_back_pixel_for_pixel_and_is_never_larger() {
        for colours in [1, 2, 17, 255, 256] {
            let pixels = frame(61, 23, colours);
            let file = encode(61, 23, &pixels);
            assert_eq!(decode(&file), Ok((61, 23, pixels.clone())), "{colours} colours");
            assert!(
                file.len() <= truecolour(61, 23, &pixels).len(),
                "{colours} colours: never larger than before"
            );
        }
        // A frame of few colours and many pixels is written with a palette, a quarter
        // of the bytes a pixel before compression.
        let pixels = frame(320, 240, 40);
        let file = encode(320, 240, &pixels);
        assert_eq!(file[25], 3, "colour type 3, a palette");
        assert_eq!(decode(&file), Ok((320, 240, pixels)));
    }

    #[test]
    fn a_frame_of_more_colours_is_written_as_before() {
        for colours in [257, 4096] {
            let pixels = frame(61, 23, colours.min(61 * 23));
            let file = encode(61, 23, &pixels);
            assert_eq!(file[25], 6, "{colours} colours: colour type 6, eight bits a channel with alpha");
            assert_eq!(file, truecolour(61, 23, &pixels));
            assert_eq!(decode(&file), Ok((61, 23, pixels)));
        }
    }

    /// FNV-1a: a hash that is the same on every machine and every Rust.
    fn hashed(bytes: &[u8]) -> u64 {
        bytes
            .iter()
            .fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3))
    }

    #[test]
    fn a_picture_kept_is_the_same_bytes_as_before() {
        // Every shot a game keeps is these bytes: a change to how the picture is
        // written as small as it can be changes every one of them.
        let palette = encode(320, 240, &frame(320, 240, 40));
        let truecolour = encode(320, 240, &frame(320, 240, 4096));
        assert_eq!((palette[25], truecolour[25]), (3, 6));
        assert_eq!((palette.len(), truecolour.len()), (633, 8948));
        assert_eq!(
            (hashed(&palette), hashed(&truecolour)),
            (12_012_024_890_114_307_041, 1_024_356_202_858_479_985)
        );
    }

    #[test]
    fn a_fast_picture_is_the_same_pixels_a_little_larger() {
        for colours in [40, 4096] {
            let pixels = frame(320, 240, colours);
            let (small, fast) = (encode(320, 240, &pixels), encode_fast(320, 240, &pixels));
            assert_eq!(decode(&fast), Ok((320, 240, pixels)), "{colours} colours");
            assert_eq!(fast[25], 6, "{colours} colours: no palette is looked for");
            assert!(fast.len() >= small.len(), "{colours} colours");
        }
    }

    #[test]
    fn a_file_frost_would_write_smaller_says_how_much() {
        let pixels = frame(320, 240, 40);
        let palette = encode(320, 240, &pixels);
        let plain = truecolour(320, 240, &pixels);
        assert_eq!(smaller_png(&plain), Some((palette.len(), true)));
        assert_eq!(smaller_png(&palette), None, "a file as frost writes it is not made smaller");
        assert_eq!(smaller_png(b"not a picture"), None);
    }

    #[test]
    fn the_same_pixels_give_the_same_bytes_and_opaque_colours_carry_no_alpha() {
        let pixels = frame(40, 40, 90);
        assert_eq!(encode(40, 40, &pixels), encode(40, 40, &pixels));
        let opaque: Vec<u8> =
            [[9, 8, 7, 255], [1, 2, 3, 255]].iter().cycle().take(16).flatten().copied().collect();
        let file = encode(4, 4, &opaque);
        assert!(!file.windows(4).any(|chunk| chunk == b"tRNS"), "no tRNS chunk when every colour is opaque");
        assert_eq!(decode(&file), Ok((4, 4, opaque)));
    }

    #[test]
    fn a_picture_says_what_made_it_in_a_text_chunk_every_reader_skips() {
        let file = encode(4, 4, &[7; 64]);
        assert_eq!(with_text(file.clone(), SET, ""), file, "nothing to say: the same bytes");
        let said = with_text(file.clone(), SET, "shadows=1 fog=0.5");
        assert_eq!(text_of(&said, SET).as_deref(), Some("shadows=1 fog=0.5"));
        assert_eq!(text_of(&file, SET), None);
        assert_eq!(
            decode(&said),
            decode(&file),
            "the same pixels, and a reader that checks every CRC reads it"
        );
        assert_eq!(crc32(b"IEND"), 0xae42_6082, "the CRC every PNG's end has");
    }
}
