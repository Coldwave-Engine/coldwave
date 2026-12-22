//! An atlas: many pictures on one, each a frame a sprite names. What the `atlas` importer
//! makes of a `.atlas.toml` file, in one of two forms:
//!
//! ```toml
//! # Pictures packed onto pages: each frame named by its file's name without `.png`.
//! pictures = ["hero/*.png", "hero/extra/sword.png"]
//! trim = true      # clear borders cut off; the frame keeps its first size
//! rotate = true    # a frame may lie a quarter turn clockwise on its page
//! page = 1024      # the largest page side; frames that do not fit go on more pages
//! [pivots]         # the point that stands on Transform, in pixels from the top left
//! "run_*" = [6, 17]
//! ```
//!
//! ```toml
//! # One sheet cut by a grid of cells, row by row from the top left; a cell is named by
//! # its place in `names` (cells after the last name have none).
//! sheet = "coins.png"
//! grid = [16, 16]
//! names = ["spin_0", "spin_1", "spin_2", "spin_3"]
//! ```
//!
//! Paths are from the atlas file's folder. A pattern is a file pattern (`pattern.rs`).
//!
//! An atlas that asks for none of `trim`, `rotate` and `page` is packed by shelves
//! (`pack.rs`), tallest first (then widest, then by name), each picture whole with its edge
//! pixels copied once outward, on the smallest page that holds them: its width a power of
//! two from 16, at which every frame fits within that width in height, and only as tall
//! as its shelves. Asking for any of them packs tightly (MaxRects). Either way, frames that
//! do not fit the largest page go on more pages. A sheet is kept as it is.
//!
//! ```text
//! "VATL", version u32 (1 or 2), frames u32, [version 2: pages u32]
//! each frame: name (length u32, UTF-8, zeros to a multiple of 4), x u32, y u32, w u32,
//!             h u32: from its page's top left, in pixels, as it lies there;
//!             version 2 also: page u32, flags u32 (1 turned, 2 a pivot), the kept part's
//!             left and top in the first picture u32 u32, the first picture's width and
//!             height u32 u32, the pivot's x and y f32 f32 (0 with none)
//! each page:  length u32, a cooked texture (VTEX 2, one level, a colour) of that
//!             length, zeros to a multiple of 4: its pixels (format 1), or, for a game
//!             that asks for blocks, the KTX2 file of its blocks (format 3)
//! ```
//!
//! An atlas of one page whose every frame is whole, unturned and has no pivot is written
//! as version 1 (one page, no more to a frame), the bytes it always cooked to.
//!
//! A page in blocks keeps its size: where a side is no whole number of 4 pixels its last
//! blocks run past it holding its edge again, as a lone picture's do, and it is kept as its
//! pixels where blocks would change it more than the game lets them (`blocks.rs`).

use crate::mesh::{Reader, Writer};
use crate::texture::Texture;

const MAGIC: &[u8; 4] = b"VATL";
const VERSION: u32 = 2;

/// The largest page, on each side.
pub const PAGE_MOST: u32 = 4096;

/// One frame: where its picture is on its page, and what it was before it was packed.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// Its name, which a sprite gives as `frame`.
    pub name: String,
    /// Its left edge on its page, in pixels.
    pub x: u32,
    /// Its top edge on its page, in pixels.
    pub y: u32,
    /// Its width on its page, in pixels: the kept part's height when it is turned.
    pub w: u32,
    /// Its height on its page, in pixels: the kept part's width when it is turned.
    pub h: u32,
    /// The page it is on, counted from 0.
    pub page: u32,
    /// Whether it lies a quarter turn clockwise on its page.
    pub turned: bool,
    /// The kept part's left and top in the first picture, and that picture's width and
    /// height: `[0, 0, w, h]` for a frame that was not trimmed.
    pub source: [u32; 4],
    /// The point of the first picture that stands on `Transform`, in pixels from its top
    /// left: None for its middle.
    pub pivot: Option<[f32; 2]>,
}

impl Frame {
    /// A frame that is its whole picture, unturned, with no pivot.
    pub fn whole(name: &str, [x, y, w, h]: [u32; 4]) -> Self {
        Self { name: name.to_owned(), x, y, w, h, page: 0, turned: false, source: [0, 0, w, h], pivot: None }
    }

    /// The kept part's width and height, as the picture stands.
    pub fn kept(&self) -> (u32, u32) {
        if self.turned {
            (self.h, self.w)
        } else {
            (self.w, self.h)
        }
    }

    /// Whether it is its whole picture on the first page, unturned and with no pivot: what
    /// an atlas of version 1 holds.
    pub fn plain(&self) -> bool {
        self.page == 0 && !self.turned && self.source == [0, 0, self.w, self.h] && self.pivot.is_none()
    }
}

/// One page: one level, a colour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// Its pixels, which are empty when it is in blocks: read [`Page::blocks`] then.
    pub texture: Texture,
    /// The page in blocks, as cooked (VTEX format 3, a KTX2 file): None for its pixels.
    pub blocks: Option<Vec<u8>>,
}

/// A cooked atlas: its frames, in the order the file gives them (by name, for patterns),
/// and the pages they are on.
#[derive(Clone, Debug, PartialEq)]
pub struct Atlas {
    /// The frames.
    pub frames: Vec<Frame>,
    /// The pages, one at least.
    pub pages: Vec<Page>,
}

impl Atlas {
    /// The frame called `name`.
    pub fn frame(&self, name: &str) -> Option<&Frame> {
        self.frames.iter().find(|frame| frame.name == name)
    }

    /// The cooked bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let first = self.pages.len() == 1 && self.frames.iter().all(Frame::plain);
        let mut out = Writer(MAGIC.to_vec());
        match first {
            true => out.words(&[1, self.frames.len() as u32]),
            false => out.words(&[VERSION, self.frames.len() as u32, self.pages.len() as u32]),
        }
        for frame in &self.frames {
            out.text(&frame.name);
            out.words(&[frame.x, frame.y, frame.w, frame.h]);
            if !first {
                let flags = u32::from(frame.turned) | u32::from(frame.pivot.is_some()) << 1;
                out.words(&[frame.page, flags]);
                out.words(&frame.source);
                out.floats(&frame.pivot.unwrap_or_default());
            }
        }
        for page in &self.pages {
            match &page.blocks {
                Some(cooked) => out.bytes(cooked),
                None => out.bytes(&page.texture.to_bytes()),
            }
        }
        out.0
    }

    /// The atlas cooked as `cooked` with each page made into blocks held by `faithful`
    /// (`blocks.rs`), or as it is for None; a page is kept as pixels where blocks are not
    /// faithful to it.
    #[cfg(feature = "cook")]
    pub(crate) fn in_blocks(cooked: Vec<u8>, faithful: Option<crate::Faithful>) -> Result<Vec<u8>, String> {
        let Some(faithful) = faithful else { return Ok(cooked) };
        let mut atlas = Self::from_bytes(&cooked)?;
        for page in &mut atlas.pages {
            let Texture { width, height, .. } = page.texture;
            // At its own size, as a lone picture: its last blocks hold its edge again, which a
            // blend at the edge reads as it reads the pixels' (`blocks::make`).
            if let crate::blocks::Made::Blocks(file) =
                crate::blocks::make(width, height, &page.texture.rgba, faithful)?
            {
                *page = Page {
                    texture: Texture { width, height, rgba: Vec::new(), colour: true, mips: Vec::new() },
                    blocks: Some(Texture::ktx2_bytes(&file, true, 0)?),
                };
            }
        }
        Ok(atlas.to_bytes())
    }

    /// Reads cooked bytes, or says why they are not an atlas this engine reads.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut read = Reader { bytes, at: 0 };
        if read.take(4).ok() != Some(MAGIC.as_slice()) {
            return Err("it is not a cooked atlas".to_owned());
        }
        let version = read.word()?;
        if version != 1 && version != VERSION {
            return Err(format!("it is an atlas of version {version}; this engine reads 1 and {VERSION}"));
        }
        let count = read.word()?;
        let pages = if version == 1 { 1 } else { read.word()? };
        let mut frames = Vec::new();
        for _ in 0..count {
            let name = read.text()?;
            let (x, y, w, h) = (read.word()?, read.word()?, read.word()?, read.word()?);
            let mut frame = Frame::whole(&name, [x, y, w, h]);
            if version == VERSION {
                let (page, flags) = (read.word()?, read.word()?);
                let source = [read.word()?, read.word()?, read.word()?, read.word()?];
                let pivot = read.floats::<2>()?;
                frame = Frame {
                    page,
                    turned: flags & 1 != 0,
                    source,
                    pivot: (flags & 2 != 0).then_some(pivot),
                    ..frame
                };
            }
            frames.push(frame);
        }
        let mut read_pages = Vec::new();
        for _ in 0..pages {
            let cooked = read.bytes()?;
            // A page in blocks is not decoded here: who draws it makes it into the device's.
            let page = match Texture::ktx2_size(&cooked) {
                Some((width, height)) => Page {
                    texture: Texture { width, height, rgba: Vec::new(), colour: true, mips: Vec::new() },
                    blocks: Some(cooked),
                },
                None => Page { texture: Texture::from_bytes(&cooked)?, blocks: None },
            };
            if !page.texture.mips.is_empty() {
                return Err("its page has levels, which an atlas's page does not".to_owned());
            }
            read_pages.push(page);
        }
        if read_pages.is_empty() {
            return Err("it has no page".to_owned());
        }
        for frame in &frames {
            let Some(page) = read_pages.get(frame.page as usize) else {
                return Err(format!("its frame \"{}\" is on a page it does not have", frame.name));
            };
            if frame.x + frame.w > page.texture.width || frame.y + frame.h > page.texture.height {
                return Err(format!("its frame \"{}\" reaches past its page", frame.name));
            }
            let (kept_w, kept_h) = frame.kept();
            let [left, top, wide, high] = frame.source;
            if left + kept_w > wide || top + kept_h > high {
                return Err(format!("its frame \"{}\" keeps more than its picture", frame.name));
            }
        }
        if read.at != bytes.len() {
            return Err("it has bytes after its pages".to_owned());
        }
        Ok(Self { frames, pages: read_pages })
    }
}

/// How the reason starts when a pattern of the atlas is wrong or matches nothing (`E0532`).
pub const PATTERN: &str = "its pattern ";

/// How the reason starts when a frame is larger than the largest page (`E0530` at the
/// command line).
pub const TOO_LARGE: &str = "a frame of it is larger than its largest page";

#[cfg(feature = "cook")]
pub use cook::matched;
#[cfg(feature = "cook")]
pub(crate) use cook::{cook, files, unique};
#[cfg(feature = "cook")]
pub(crate) use pack::{packed, Options, Picture};

#[cfg(feature = "cook")]
mod cook;
#[cfg(feature = "cook")]
mod pack;

#[cfg(test)]
mod tests;
