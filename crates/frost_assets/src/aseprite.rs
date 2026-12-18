//! Aseprite files (`.aseprite`, `.ase`) cooked onto an atlas: what the `aseprite` importer
//! makes of one, for the tools alone (a player is given the atlas and the clips as it reads
//! any, by `frost export`).
//!
//! - Every frame, its visible layers flattened, is a frame of the atlas named by its number
//!   from 0 (`"0"`, `"1"`, ...), trimmed and packed tightly; frames of the same pixels are
//!   packed once and share their place.
//! - Every tag is a clip ([`TagClip`]): its frames in the order shown, each listed once a
//!   unit of time it lasts (`clips.rs`).
//! - Every slice is a frame of its own, named by the slice, cut from the frame of its first
//!   key; its pivot is its frame's, and that of every frame its keys cover, as a point of
//!   the canvas. Its nine-slice centre is kept as borders ([`Cooked::borders`]).
//!
//! ```text
//! "VASE", version u32 (1), the atlas's VATL bytes (length u32, bytes, zeros to 4),
//! clips u32, each: name (text), unit u32, looped u32, frames u32, each frame u32;
//! borders u32, each: frame name (text), left u32, right u32, top u32, bottom u32;
//! notes u32, each a text
//! ```

use crate::atlas::{Atlas, Frame};
use crate::mesh::{Reader, Writer};

mod clips;
mod flat;
mod read;

pub use clips::TagClip;

const MAGIC: &[u8; 4] = b"VASE";
/// The most pixels the cook makes of one file: its frames' canvases and its slices.
const PIXELS_MOST: u64 = 128 << 20;
const VERSION: u32 = 1;

/// The file name endings of an Aseprite file, in lower case.
pub const ENDINGS: [&str; 2] = [".aseprite", ".ase"];

/// Whether `name` is an Aseprite file's, by its ending.
pub fn is(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ENDINGS.iter().any(|end| lower.len() > end.len() && lower.ends_with(end))
}

/// What an Aseprite file cooks to.
#[derive(Clone, Debug, PartialEq)]
pub struct Cooked {
    /// Its frames and slices, on pages: what a game draws.
    pub atlas: Atlas,
    /// Its tags as clips, in the file's order.
    pub clips: Vec<TagClip>,
    /// The nine-slice borders of the frames its slices make, by frame name: left, right,
    /// top and bottom, in pixels.
    pub borders: Vec<(String, [u32; 4])>,
    /// What the cook says of it: a frame shorter than a step, shown for one.
    pub notes: Vec<String>,
}

impl Cooked {
    /// The cooked bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Writer(MAGIC.to_vec());
        out.words(&[VERSION]);
        out.bytes(&self.atlas.to_bytes());
        out.words(&[self.clips.len() as u32]);
        for clip in &self.clips {
            out.text(&clip.name);
            out.words(&[clip.unit, u32::from(clip.looped), clip.frames.len() as u32]);
            out.words(&clip.frames);
        }
        out.words(&[self.borders.len() as u32]);
        for (name, borders) in &self.borders {
            out.text(name);
            out.words(borders);
        }
        out.words(&[self.notes.len() as u32]);
        for note in &self.notes {
            out.text(note);
        }
        out.0
    }

    /// Reads cooked bytes, or says why they are not what an Aseprite file cooks to.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut read = Reader { bytes, at: 0 };
        if read.take(4).ok() != Some(MAGIC.as_slice()) {
            return Err("it is not a cooked Aseprite file".to_owned());
        }
        let version = read.word()?;
        if version != VERSION {
            return Err(format!(
                "it is a cooked Aseprite file of version {version}; this engine reads {VERSION}"
            ));
        }
        let atlas = Atlas::from_bytes(&read.bytes()?)?;
        let count = read.word()?;
        let mut clips = Vec::new();
        for _ in 0..count {
            let name = read.text()?;
            let (unit, looped, length) = (read.word()?, read.word()? != 0, read.word()? as usize);
            if length > bytes.len() / 4 {
                return Err("a clip in it is longer than its bytes".to_owned());
            }
            let frames = (0..length).map(|_| read.word()).collect::<Result<Vec<_>, _>>()?;
            if frames.iter().any(|&frame| frame as usize >= atlas.frames.len()) || unit == 0 {
                return Err(format!("its clip \"{name}\" shows a frame it has not"));
            }
            clips.push(TagClip { name, frames, unit, looped });
        }
        let mut borders = Vec::new();
        for _ in 0..read.word()? {
            let name = read.text()?;
            borders.push((name, [read.word()?, read.word()?, read.word()?, read.word()?]));
        }
        let mut notes = Vec::new();
        for _ in 0..read.word()? {
            notes.push(read.text()?);
        }
        if read.at != bytes.len() {
            return Err("it has bytes after its notes".to_owned());
        }
        Ok(Self { atlas, clips, borders, notes })
    }
}

/// Cooks an Aseprite file, or says why it cannot, as the end of a sentence about the file.
/// Its pages are made into blocks held by `blocks` where they are faithful to them, as an
/// atlas's are.
pub(crate) fn cook(source: &[u8], blocks: Option<crate::Faithful>) -> Result<Vec<u8>, String> {
    let mut made = cooked(source)?;
    if blocks.is_some() {
        made.atlas = Atlas::from_bytes(&Atlas::in_blocks(made.atlas.to_bytes(), blocks)?)?;
    }
    Ok(made.to_bytes())
}

/// What an Aseprite file cooks to.
fn cooked(source: &[u8]) -> Result<Cooked, String> {
    let file = read::read(source)?;
    flat::check(&file)?;
    let (width, height) = (file.width, file.height);
    // What the cook makes is bounded before it is made: each frame a canvas, each slice a
    // picture, however few bytes say so.
    let slices: u64 = file
        .slices
        .iter()
        .filter_map(|slice| slice.keys.first())
        .map(|key| key.bounds[2] as u64 * key.bounds[3] as u64)
        .sum();
    let made = file.frames.len() as u64 * u64::from(width) * u64::from(height) + slices;
    if made > PIXELS_MOST {
        return Err(format!(
            "its frames and slices are {made} pixels, and the cook makes {PIXELS_MOST} at most: make its canvas smaller or give it fewer frames"
        ));
    }
    flat::work(&file)?;
    // Each frame, and each slice cut from the frame of its first key, as a picture; the
    // same pixels packed once, found by a hash of them.
    let mut pictures: Vec<crate::atlas::Picture> = Vec::new();
    let mut by_hash: std::collections::HashMap<u64, Vec<usize>> = std::collections::HashMap::new();
    let mut names: Vec<(String, usize)> = Vec::new();
    let mut keep = |name: String, w: u32, h: u32, rgba: Vec<u8>| {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (w, h, &rgba).hash(&mut hasher);
        let same = by_hash.entry(hasher.finish()).or_default();
        let found = same
            .iter()
            .copied()
            .find(|&at| pictures[at].w == w && pictures[at].h == h && pictures[at].rgba == rgba);
        let at = found.unwrap_or_else(|| {
            pictures.push(crate::atlas::Picture { name: name.clone(), w, h, rgba });
            same.push(pictures.len() - 1);
            pictures.len() - 1
        });
        names.push((name, at));
    };
    let mut flattened: Vec<Vec<u8>> = Vec::with_capacity(file.frames.len());
    for number in 0..file.frames.len() {
        let rgba = flat::flatten(&file, number)?;
        keep(number.to_string(), width, height, rgba.clone());
        flattened.push(rgba);
    }
    let mut borders = Vec::new();
    let mut pivots: Vec<Option<(String, [f32; 2])>> = vec![None; file.frames.len()];
    let mut slice_pivots = Vec::new();
    for slice in &file.slices {
        let Some(first) = slice.keys.first() else { continue };
        let number = (first.frame as usize).min(file.frames.len() - 1);
        let [left, top, w, h] = first.bounds;
        let whole = &flattened[number];
        let mut rgba = vec![0u8; w as usize * h as usize * 4];
        for row in 0..h {
            for column in 0..w {
                let (x, y) = (i64::from(left) + i64::from(column), i64::from(top) + i64::from(row));
                if x >= 0 && y >= 0 && x < i64::from(width) && y < i64::from(height) {
                    let from = (y as usize * width as usize + x as usize) * 4;
                    let to = (row as usize * w as usize + column as usize) * 4;
                    rgba[to..to + 4].copy_from_slice(&whole[from..from + 4]);
                }
            }
        }
        keep(slice.name.clone(), w as u32, h as u32, rgba);
        if let Some([cx, cy, cw, ch]) = first.centre {
            let side = |value: i32| value.clamp(0, i32::MAX) as u32;
            borders.push((slice.name.clone(), [side(cx), side(w - cx - cw), side(cy), side(h - cy - ch)]));
        }
        slice_pivots.push((slice.name.clone(), first.pivot.map(|[x, y]| [x as f32, y as f32])));
        // Each key's pivot, from its frame to the next key's, as a point of the canvas.
        for (at, key) in slice.keys.iter().enumerate() {
            let Some([px, py]) = key.pivot else { continue };
            let end = slice.keys.get(at + 1).map_or(file.frames.len(), |next| next.frame as usize);
            let point = [(key.bounds[0] + px) as f32, (key.bounds[1] + py) as f32];
            let start = (key.frame as usize).min(file.frames.len());
            for (frame, pivot) in pivots.iter_mut().enumerate().take(end).skip(start) {
                if let Some((other, _)) = pivot {
                    return Err(format!(
                        "frame {frame}: the slices \"{other}\" and \"{}\" both give it a pivot: give one of them none",
                        slice.name
                    ));
                }
                *pivot = Some((slice.name.clone(), point));
            }
        }
    }
    let options =
        crate::atlas::Options { trim: true, rotate: false, most: crate::atlas::PAGE_MOST, tight: true };
    let packed = crate::atlas::packed(pictures, options)?;
    // Every name in the file's order: the frames, then the slices; the same pixels at the
    // same place.
    let mut frames = Vec::with_capacity(names.len());
    let mut by_picture: Vec<Option<&Frame>> = Vec::new();
    for (name, at) in &names {
        if by_picture.len() <= *at {
            by_picture.resize(*at + 1, None);
        }
        if by_picture[*at].is_none() {
            by_picture[*at] = packed.frames.iter().find(|frame| frame.name == *name);
        }
        let found = by_picture[*at].ok_or_else(|| format!("its picture \"{name}\" was not packed"))?;
        frames.push(Frame { name: name.clone(), ..found.clone() });
    }
    crate::atlas::unique(&frames).map_err(|reason| {
        format!("{reason}: a slice is named as a frame is (frames are named by their numbers from 0)")
    })?;
    for (frame, pivot) in frames.iter_mut().zip(&pivots) {
        frame.pivot = pivot.as_ref().map(|(_, point)| *point);
    }
    for (name, pivot) in slice_pivots {
        if let Some(frame) = frames.iter_mut().find(|frame| frame.name == name) {
            frame.pivot = pivot;
        }
    }
    let mut clips = Vec::new();
    let mut notes = Vec::new();
    for tag in &file.tags {
        if clips.iter().any(|clip: &TagClip| clip.name == tag.name) {
            return Err(format!("two of its tags are called \"{}\"", tag.name));
        }
        let (clip, said) = clips::clip(&file, tag)?;
        clips.push(clip);
        notes.extend(said);
    }
    Ok(Cooked { atlas: Atlas { frames, pages: packed.pages }, clips, borders, notes })
}

#[cfg(test)]
mod bounds;
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod real;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) mod write;
