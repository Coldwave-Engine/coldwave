//! Reading JPEG pictures, for the cook alone: a tool decodes a JPEG once, when it imports
//! the picture, and what a player loads is the cooked texture, so no player carries a
//! JPEG reader (`frost_player` is built without the `cook` feature, which this is under).
//!
//! The decoder is `zune-jpeg` (the numbers and the choice are in `DEPS.md`), built with
//! none of its features: its processor-specific paths are then not compiled, the crate
//! forbids `unsafe`, and what is left works in whole numbers only (the inverse transform,
//! the upsampling of halved colour, YCbCr to RGB), so one file decodes to the same bytes
//! on every machine. A test holds that to stored checksums. It reads what nearly every
//! JPEG is: baseline and progressive, eight bits a sample, grey, YCbCr at any usual
//! subsampling, and Adobe's CMYK and YCCK. What it does not read is refused by name
//! before the decoder sees it (`frame`): twelve bits a sample, lossless, arithmetic
//! coding, hierarchical.
//!
//! The picture comes out as the file stores it. An EXIF orientation is not applied:
//! glTF says a reader must ignore it, and a sprite's file is read by the same rule.
//!
//! A file is never trusted: its size is read from its frame header and held to
//! `LONGEST_SIDE` before anything is allocated (so the most a file can make the tool
//! hold is a picture of that size: 256 MB of pixels and, for a progressive one, twice
//! that again while it is read); a file that does not go on to its end marker is refused
//! as cut short (`ends`), where most readers show its last rows grey; and the decoder
//! runs in its strict mode, at most 100 passes of a progressive file.

use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

/// The longest side of a picture, in pixels: the PNG reader's limit.
const LONGEST_SIDE: u32 = 8192;

/// What every refusal of a JPEG file has in it, after "it" or the picture's name
/// (`E0534` at the command line and at load, [`crate::refusal_code`]).
pub const REFUSED: &str = crate::JPEG_REFUSED;

/// What to do about a JPEG this engine does not read.
const CURE: &str =
    "save it again as an ordinary JPEG (baseline or progressive, 8 bits a channel) or as a PNG file";

/// Whether `file` starts as a JPEG file does: a picture's kind is told by its first
/// bytes, never by its name.
pub fn is(file: &[u8]) -> bool {
    file.starts_with(&[0xff, 0xd8, 0xff])
}

/// What a JPEG file's frame header says.
struct Frame {
    width: u32,
    height: u32,
    /// 1 grey, 3 colour, 4 CMYK or YCCK.
    components: u8,
    /// Where the segment after the frame header starts.
    after: usize,
}

/// How a file cut short, in its headers or (`pixels`) after them, is refused.
fn cut(pixels: bool) -> String {
    let part = if pixels { "before its pixels do" } else { "inside its header" };
    format!("it {REFUSED}that ends {part}: the file is cut short or damaged. Export it again from the program that made it")
}

/// Walks the file's segments to its frame header and reads it, refusing by name each
/// kind of JPEG the decoder does not read. Nothing is decoded and nothing allocated.
fn frame(file: &[u8]) -> Result<Frame, String> {
    let cut = || cut(false);
    let unread = |what: &str| format!("it {REFUSED}of a kind this engine does not read ({what}): {CURE}");
    if !is(file) {
        return Err(format!("it is not a JPEG file: {CURE}"));
    }
    let mut at = 2;
    loop {
        let (&mark, &kind) = (file.get(at).ok_or_else(cut)?, file.get(at + 1).ok_or_else(cut)?);
        if mark != 0xff {
            return Err(format!("it {REFUSED}whose header is damaged (a part of it starts with no marker). Export it again from the program that made it"));
        }
        match kind {
            // A fill byte before a marker, and the markers that stand alone.
            0xff => at += 1,
            0x01 | 0xd0..=0xd8 => at += 2,
            0xd9 | 0xda => return Err(cut()),
            // A frame header: every SOF but the three tables that share its numbers.
            0xc0..=0xcf if !matches!(kind, 0xc4 | 0xc8 | 0xcc) => {
                let body = file.get(at + 4..at + 10).ok_or_else(cut)?;
                let (depth, components) = (body[0], body[5]);
                let (height, width) = (
                    u32::from(u16::from_be_bytes([body[1], body[2]])),
                    u32::from(u16::from_be_bytes([body[3], body[4]])),
                );
                let after = at + 2 + usize::from(u16::from_be_bytes([file[at + 2], file[at + 3]]));
                return match kind {
                    0xc3 | 0xc7 | 0xcb | 0xcf => Err(unread("lossless JPEG")),
                    0xc9 | 0xca | 0xcd | 0xce => Err(unread("arithmetic coding")),
                    0xc5 | 0xc6 => Err(unread("hierarchical JPEG")),
                    _ if depth != 8 => Err(unread(&format!("{depth} bits a sample"))),
                    _ if !matches!(components, 1 | 3 | 4) => {
                        Err(unread(&format!("{components} colour components")))
                    }
                    _ if height == 0 && width != 0 => Err(unread("its height written after its pixels")),
                    _ if width == 0 || width > LONGEST_SIDE || height > LONGEST_SIDE => Err(format!(
                        "it {REFUSED}of {width} by {height} pixels, and a side must be from 1 to {LONGEST_SIDE}: scale it down"
                    )),
                    _ => Ok(Frame { width, height, components, after }),
                };
            }
            // Any other segment: its length, which counts its own two bytes.
            _ => at += 2 + length(file, at).ok_or_else(cut)?,
        }
    }
}

/// The length the segment at `at` gives itself, which counts its own two bytes.
fn length(file: &[u8], at: usize) -> Option<usize> {
    let length = file.get(at + 2..at + 4)?;
    Some(usize::from(u16::from_be_bytes([length[0], length[1]]))).filter(|length| *length >= 2)
}

/// Whether the file goes on from `at` (the segment after its frame header) through its
/// scans to its end marker: a file cut short anywhere does not, and is refused by this
/// rather than read with its last rows made up. Bytes after the end marker are let be.
fn ends(file: &[u8], mut at: usize) -> bool {
    loop {
        let (Some(&mark), Some(&kind)) = (file.get(at), file.get(at + 1)) else { return false };
        match (mark, kind) {
            (0xff, 0xd9) => return true,
            (0xff, 0xff) => at += 1,
            (0xff, 0x01 | 0xd0..=0xd8) => at += 2,
            // A scan: its header, then its pixels up to the next marker. Among them FF is
            // followed by 00 (a byte FF of the pixels), or is a restart marker or fill.
            (0xff, 0xda) => {
                let Some(length) = length(file, at) else { return false };
                at += 2 + length;
                loop {
                    match (file.get(at), file.get(at + 1)) {
                        (Some(0xff), Some(0x00 | 0xd0..=0xd7)) => at += 2,
                        (Some(0xff), Some(0xff)) => at += 1,
                        (Some(0xff), Some(_)) => break,
                        (Some(_), _) => at += 1,
                        (None, _) => return false,
                    }
                }
            }
            (0xff, _) => {
                let Some(length) = length(file, at) else { return false };
                at += 2 + length;
            }
            _ => return false,
        }
    }
}

/// A JPEG file's width and height, from its headers alone. The error says what is wrong
/// with the file, as [`decode`] would.
pub fn size(file: &[u8]) -> Result<(u32, u32), String> {
    frame(file).map(|frame| (frame.width, frame.height))
}

/// Decodes a JPEG file into its width, height and RGBA bytes, the top row first, eight
/// bits a channel, alpha 255 everywhere (a JPEG has none). The same file gives the same
/// bytes on every machine. The error says what is wrong with the file and what to do, as
/// the end of a sentence about it.
pub fn decode(file: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let frame = frame(file)?;
    if !ends(file, frame.after) {
        return Err(cut(true));
    }
    // Grey comes out as grey and four inks as three colours, each made RGBA below: the
    // decoder's own RGBA is right for a file of three components only (asked for RGBA of
    // four inks, 0.5.15 writes them three bytes apart into rows four bytes a pixel).
    let wanted = match frame.components {
        1 => ColorSpace::Luma,
        3 => ColorSpace::RGBA,
        _ => ColorSpace::RGB,
    };
    let options = DecoderOptions::default()
        .set_strict_mode(true)
        .set_max_width(LONGEST_SIDE as usize)
        .set_max_height(LONGEST_SIDE as usize)
        .jpeg_set_out_colorspace(wanted);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(file), options);
    let damaged = |what: String| {
        format!(
            "it {REFUSED}that is damaged ({what}). Export it again from the program that made it, or {CURE}"
        )
    };
    // The decoder has been given every cut and many damaged files of the tests and gave
    // an answer to each; should a file no test has met make it panic, that is an answer
    // too, and not the end of the tool.
    let decoded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| decoder.decode()));
    let pixels = match decoded {
        Ok(pixels) => pixels.map_err(|error| damaged(error.to_string()))?,
        Err(_) => return Err(damaged("the decoder gave up on it".to_owned())),
    };
    let (width, height) = (frame.width, frame.height);
    let count = width as usize * height as usize;
    if decoder.dimensions() != Some((width as usize, height as usize)) {
        return Err(damaged("its headers disagree about its size".to_owned()));
    }
    let rgba: Vec<u8> = match (frame.components, pixels.len()) {
        (1, length) if length == count => pixels.iter().flat_map(|grey| [*grey, *grey, *grey, 255]).collect(),
        (3, length) if length == count * 4 => pixels,
        (4, length) if length == count * 3 => {
            pixels.as_chunks::<3>().0.iter().flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 255]).collect()
        }
        _ => return Err(damaged("it holds another number of pixels than its header says".to_owned())),
    };
    Ok((width, height, rgba))
}
