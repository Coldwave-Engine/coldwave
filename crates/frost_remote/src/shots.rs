//! Comparing a shot with the picture kept of it. A shot is a named frame a project lists
//! under `shots` ([`Shot`](crate::Shot)): the picture after so many steps of the recorded
//! input. Taking them again and ranking what changed is `frost check --shots`; the idea
//! is a game bench's shot plan, cut down to what a deterministic run needs: a step
//! stands for its place, device, layout and seed.

use std::path::Path;

use crate::error::RemoteError;
use frost_assets::image::decode;

/// Two pictures of one shot, compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compared {
    /// The size of the picture that was kept, and of the one taken now.
    pub sizes: ((u32, u32), (u32, u32)),
    /// How many pixels differ by more than one step of a channel. One step is what two
    /// graphics adapters may round apart, and is not a change. With two sizes, every pixel.
    pub differing: u64,
    /// The largest difference in any channel of any pixel, 0 to 255.
    pub largest: u8,
    /// What is wrong with the new picture that was not wrong with the kept one, if
    /// anything: it is all one colour (a frame that did not draw), or nearly all white.
    pub dull: Option<&'static str>,
}

impl Compared {
    /// The pixels of the picture taken now.
    pub fn pixels(&self) -> u64 {
        u64::from(self.sizes.1 .0) * u64::from(self.sizes.1 .1)
    }

    /// Whether the shot is as it was kept.
    pub fn same(&self) -> bool {
        self.differing == 0 && self.dull.is_none()
    }
}

/// What is wrong with a picture as a whole, if anything.
fn dull(pixels: &[u8]) -> Option<&'static str> {
    let (pixels, _) = pixels.as_chunks::<4>();
    let first = pixels.first()?;
    if pixels.iter().all(|pixel| pixel == first) {
        return Some("it is all one colour");
    }
    let white = pixels.iter().filter(|pixel| pixel[..3].iter().all(|channel| *channel >= 250)).count();
    (white * 100 >= pixels.len() * 98).then_some("it is blown out: nearly all white")
}

/// A picture of where the shot taken now (`taken`) differs from the picture kept of it
/// (`kept`, the PNG at `file`): the new frame faded to grey, with every pixel that differs
/// by more than one step of a channel (what [`compare`] counts) in solid magenta. Of two
/// sizes, the new frame as it is. `frost test --write` writes it beside the picture it
/// replaces, as `shots/NAME.diff.png`, for the change to be seen before it is committed.
pub fn difference(file: &Path, kept: &[u8], taken: &[u8]) -> Result<Vec<u8>, RemoteError> {
    let unread = |reason: String| RemoteError::Image { path: file.to_owned(), reason };
    let (was_width, was_height, was) = decode(kept).map_err(unread)?;
    let (width, height, is) = decode(taken).map_err(unread)?;
    if (was_width, was_height) != (width, height) {
        return Ok(taken.to_vec());
    }
    let mut shown = Vec::with_capacity(is.len());
    for (a, b) in was.as_chunks::<4>().0.iter().zip(is.as_chunks::<4>().0) {
        let most = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
        let pixel = match most > 1 {
            true => [255, 0, 255, 255],
            false => {
                let light = (u32::from(b[0]) * 3 + u32::from(b[1]) * 6 + u32::from(b[2])) / 10;
                let grey = (160 + light / 4) as u8;
                [grey, grey, grey, 255]
            }
        };
        shown.extend_from_slice(&pixel);
    }
    Ok(crate::picture::encode_fast(width, height, &shown))
}

/// PNG pictures side by side, left to right, in one picture: each made the first's height
/// (nearest pixel, its shape kept), with a gap of 8 dark pixels between. What `frost run
/// --beside` writes (a frame beside the reference it is drawn to match) and `--compare`
/// (a frame, the frame with one switch flipped, and their [`difference`]).
pub fn side_by_side(file: &Path, pictures: &[&[u8]]) -> Result<Vec<u8>, RemoteError> {
    const GAP: u32 = 8;
    let unread = |reason: String| RemoteError::Image { path: file.to_owned(), reason };
    let decoded =
        pictures.iter().map(|picture| decode(picture).map_err(unread)).collect::<Result<Vec<_>, _>>()?;
    let tall = decoded.first().map_or(1, |(_, height, _)| (*height).max(1));
    let wide_of = |(width, height, _): &(u32, u32, Vec<u8>)| {
        (u64::from(*width) * u64::from(tall)).div_ceil(u64::from((*height).max(1))) as u32
    };
    let wide = decoded.iter().map(wide_of).sum::<u32>() + GAP * (decoded.len() as u32).saturating_sub(1);
    let mut out = [28u8, 34, 48, 255].repeat(wide as usize * tall as usize);
    let mut left = 0;
    for picture in &decoded {
        let (width, height, rgba) = picture;
        let across = wide_of(picture);
        for y in 0..tall {
            let from_y = (u64::from(y) * u64::from(*height) / u64::from(tall)) as u32;
            for x in 0..across {
                let from_x = (u64::from(x) * u64::from(*width) / u64::from(across.max(1))) as u32;
                let from = ((from_y * width + from_x) * 4) as usize;
                let to = ((y * wide + left + x) * 4) as usize;
                out[to..to + 4].copy_from_slice(&rgba[from..from + 4]);
            }
        }
        left += across + GAP;
    }
    Ok(crate::picture::encode_fast(wide, tall, &out))
}

/// Compares the picture kept of a shot (`kept`, the PNG at `file`) with the one taken
/// now, also a PNG. A kept picture that is not a PNG this engine reads is `E0409`.
pub fn compare(file: &Path, kept: &[u8], taken: &[u8]) -> Result<Compared, RemoteError> {
    let unread = |reason: String| RemoteError::Image { path: file.to_owned(), reason };
    let (was_width, was_height, was) = decode(kept).map_err(unread)?;
    let (width, height, is) = decode(taken).map_err(unread)?;
    let sizes = ((was_width, was_height), (width, height));
    let dull = dull(&is).filter(|_| dull(&was).is_none());
    if sizes.0 != sizes.1 {
        return Ok(Compared { sizes, differing: u64::from(width) * u64::from(height), largest: 255, dull });
    }
    let (mut differing, mut largest) = (0, 0);
    for (a, b) in was.as_chunks::<4>().0.iter().zip(is.as_chunks::<4>().0) {
        let most = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
        differing += u64::from(most > 1);
        largest = largest.max(most);
    }
    Ok(Compared { sizes, differing, largest, dull })
}
