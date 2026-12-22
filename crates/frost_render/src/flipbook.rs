//! Clips the renderer plays itself, a frame for an age: a speck's over its life, a tile's
//! on the game's clock. Each is a clip of the project's `[clips]`, handed over as its frames
//! laid out ([`Renderer::set_flipbook`]).

use std::collections::HashMap;

use crate::frames::Frames;
use crate::pictures::Picture;
use crate::Renderer;

/// A clip a speck or a tile may play, as the renderer draws it: its frames in the order shown (a
/// ping-pong clip's there and back already laid out), each the part of `image` it shows
/// or the name of a frame of the atlas `image`, at `fps` frames a second, round again or
/// held on its last.
#[derive(Clone, Debug, PartialEq)]
pub struct Flipbook {
    /// The picture, or the atlas, its frames are on.
    pub image: String,
    /// Its frames, in the order shown.
    pub frames: Vec<Leaf>,
    /// Frames a second.
    pub fps: f32,
    /// Whether it starts again after its last frame.
    pub looped: bool,
}

/// One frame of a [`Flipbook`].
#[derive(Clone, Debug, PartialEq)]
pub enum Leaf {
    /// The part of its picture: left, top, width and height, in pixels.
    Part([i32; 4]),
    /// A frame of its atlas, by name.
    Frame(String),
}

impl Flipbook {
    /// The frame it shows `age` seconds in: round again when it loops, else held on its
    /// last. It has one at least.
    fn leaf(&self, age: f32) -> &Leaf {
        let shown = (age.max(0.0) * self.fps) as usize;
        let count = self.frames.len();
        &self.frames[if self.looped { shown % count } else { shown.min(count - 1) }]
    }
}

impl Renderer {
    /// Gives specks and tilemaps the clip called `name` to play: a burst whose `clip`
    /// names it shows each speck's frame of it for the speck's age, a map whose `clips`
    /// names it the frame of the step drawn ([`Renderer::set_clock`]). Given again, it is
    /// the new one.
    pub fn set_flipbook(&mut self, name: &str, book: Flipbook) {
        self.flipbooks.insert(name.to_owned(), book);
    }
}

/// What a speck or a tile is drawn from: the picture (by its place among the pictures and its name)
/// and the part of it, as uv (left, top, right, bottom, from 0 to 1), with its height for a
/// width of one. `None` draws a square of colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Face<'a> {
    pub(crate) at: u32,
    pub(crate) name: &'a str,
    pub(crate) uv: [f32; 4],
    pub(crate) tall: f32,
}

/// What the renderer knows of pictures, for the specks and the tiles that play a clip.
pub(crate) struct Known<'a> {
    pub(crate) named: &'a HashMap<String, u32>,
    pub(crate) pictures: &'a [Picture],
    pub(crate) frames: &'a Frames,
    pub(crate) flipbooks: &'a HashMap<String, Flipbook>,
}

impl<'a> Known<'a> {
    /// The picture of `image` and the uv of `part` (left, top, width, height in pixels)
    /// on it, with its height for a width of one.
    fn part(&self, image: &str, part: [f32; 4]) -> Option<Face<'a>> {
        let (name, at) = self.named.get_key_value(image)?;
        let picture = self.pictures.get(*at as usize)?;
        let (w, h) = picture.spread();
        let [left, top, wide, high] = part;
        let (w, h) = (w as f32, h as f32);
        let uv = [left / w, top / h, (left + wide) / w, (top + high) / h];
        Some(Face { at: *at, name, uv, tall: if wide > 0.0 { high / wide } else { 1.0 } })
    }

    /// The whole picture `image`, or its atlas frame `frame`.
    fn framed(&self, image: &str, frame: &str) -> Option<Face<'a>> {
        if frame.is_empty() {
            let picture = self.pictures.get(*self.named.get(image)? as usize)?;
            return self.part(image, [0.0, 0.0, picture.width as f32, picture.height as f32]);
        }
        let (framed, page) = self.frames.paged(image, frame)?;
        self.part(page, framed.rect.map(|n| n as f32))
    }

    /// What the clip `clip` shows `age` seconds in, its frames on `image` when it names no
    /// picture of its own. None for a clip it was not given, or one of no frames.
    pub(crate) fn clip(&self, image: &str, clip: &str, age: f32) -> Option<Face<'a>> {
        let book = self.flipbooks.get(clip).filter(|book| !book.frames.is_empty())?;
        let image = if book.image.is_empty() { image } else { &book.image };
        match book.leaf(age) {
            Leaf::Part(part) => self.part(image, part.map(|n| n as f32)),
            Leaf::Frame(name) => self.framed(image, name),
        }
    }

    /// What a speck of `age` seconds of a burst with this `image`, `frame` and `clip` shows,
    /// cut to the cell of its `sheet` (`frost_core::Speck::sheet`).
    #[cfg(feature = "specks")]
    pub(crate) fn face(
        &self,
        [image, frame, clip]: [&str; 3],
        age: f32,
        sheet: [f32; 4],
    ) -> Option<Face<'a>> {
        let face = match self.flipbooks.get(clip).filter(|book| !book.frames.is_empty()) {
            None if image.is_empty() => return None,
            None => self.framed(image, frame)?,
            Some(_) => self.clip(image, clip, age)?,
        };
        if sheet == [0.0, 0.0, 1.0, 1.0] {
            return Some(face);
        }
        let [left, top, right, bottom] = face.uv;
        let (wide, high) = (right - left, bottom - top);
        let [x, y, w, h] = sheet;
        let uv = [left + wide * x, top + high * y, left + wide * (x + w), top + high * (y + h)];
        Some(Face { uv, tall: face.tall * h / w, ..face })
    }
}
