//! The calls into `ttf.c`, the C file that holds stb_truetype: the one file of this
//! crate with `unsafe` in it. Everything here takes and gives numbers and bytes; a
//! [`Face`] is safe to use from anywhere.
//!
//! stb_truetype gives no security guarantee and must not be given untrusted files: it
//! trusts the offsets a font file states. A [`Face`] is made only of a font a game ships.
#![allow(unsafe_code)]

use std::ffi::{c_int, c_uchar, c_void};

unsafe extern "C" {
    fn frost_ttf_state_size() -> c_int;
    fn frost_ttf_open(state: *mut c_void, data: *const c_uchar) -> c_int;
    fn frost_ttf_glyph(state: *const c_void, character: c_int) -> c_int;
    fn frost_ttf_line(state: *const c_void, size: f32, out3: *mut f32);
    fn frost_ttf_advance(state: *const c_void, size: f32, glyph: c_int) -> f32;
    fn frost_ttf_kern(state: *const c_void, size: f32, first: c_int, second: c_int) -> f32;
    fn frost_ttf_box(state: *const c_void, size: f32, glyph: c_int, shear: f32, out4: *mut c_int);
    fn frost_ttf_draw(
        state: *const c_void,
        size: f32,
        glyph: c_int,
        shear: f32,
        out: *mut c_uchar,
        width: c_int,
        height: c_int,
        stride: c_int,
    );
}

/// One font file, read. It owns the file's bytes, which the library's state points into.
#[derive(Debug)]
pub(crate) struct Face {
    /// The file. Never changed or moved out while `state` lives: its heap block stays
    /// where it is when the `Face` itself moves.
    data: Box<[u8]>,
    /// The library's state, as words so that it is aligned for the pointers in it.
    state: Box<[u64]>,
}

/// A glyph's coverage: one byte a pixel, rows from the top, and where its top-left
/// corner is from the pen's place on the baseline (x to the right, y downwards).
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Bitmap {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<u8>,
}

impl Face {
    /// Reads a TrueType or OpenType font file. `None` when it is not one the library
    /// reads. A file under twelve bytes is refused here, before the library sees it.
    pub(crate) fn open(data: Vec<u8>) -> Option<Self> {
        if data.len() < 12 {
            return None;
        }
        let data = data.into_boxed_slice();
        // SAFETY: the function takes no arguments and returns a compile-time size.
        let size = unsafe { frost_ttf_state_size() } as usize;
        let mut state = vec![0u64; size.div_ceil(8)].into_boxed_slice();
        // SAFETY: `state` is at least `frost_ttf_state_size()` writable bytes, aligned to 8.
        // `data` is a font file's bytes on the heap, which this `Face` owns and never
        // changes, so the pointers the state keeps into it stay valid as long as `state`.
        // The library trusts the file's own offsets: see the top of this file.
        let opened = unsafe { frost_ttf_open(state.as_mut_ptr().cast(), data.as_ptr()) };
        (opened != 0).then_some(Self { data, state })
    }

    fn state(&self) -> *const c_void {
        debug_assert!(!self.data.is_empty());
        self.state.as_ptr().cast()
    }

    /// The font's glyph for a character, or `None` when it has none.
    pub(crate) fn glyph(&self, character: char) -> Option<u32> {
        // SAFETY: `state` was filled by `frost_ttf_open` and its font data is alive.
        let glyph = unsafe { frost_ttf_glyph(self.state(), character as c_int) };
        (glyph > 0).then_some(glyph as u32)
    }

    /// At `size` pixels to the em: how far letters reach above the baseline, how far
    /// below (negative), and the gap between lines.
    pub(crate) fn line(&self, size: f32) -> (f32, f32, f32) {
        let mut out = [0.0f32; 3];
        // SAFETY: as in `glyph`; `out` is three writable floats.
        unsafe { frost_ttf_line(self.state(), size, out.as_mut_ptr()) };
        (out[0], out[1], out[2])
    }

    /// How far the pen moves after a glyph.
    pub(crate) fn advance(&self, size: f32, glyph: u32) -> f32 {
        // SAFETY: as in `glyph`. The library checks a glyph number against the font's count.
        unsafe { frost_ttf_advance(self.state(), size, glyph as c_int) }
    }

    /// How much the pen moves between two glyphs of this font beyond the first's advance.
    pub(crate) fn kern(&self, size: f32, first: u32, second: u32) -> f32 {
        // SAFETY: as in `advance`.
        unsafe { frost_ttf_kern(self.state(), size, first as c_int, second as c_int) }
    }

    /// Draws a glyph, its outline sheared right by `slant` times its height above the
    /// baseline. A glyph with nothing to draw (a space) has no pixels.
    pub(crate) fn draw(&self, size: f32, glyph: u32, slant: f32) -> Bitmap {
        let mut bounds = [0 as c_int; 4];
        // SAFETY: as in `advance`; `bounds` is four writable ints.
        unsafe { frost_ttf_box(self.state(), size, glyph as c_int, slant, bounds.as_mut_ptr()) };
        let [left, top, right, bottom] = bounds;
        // A font that states an absurd box is drawn as nothing instead of asked for
        // a picture of that size.
        let (width, height) = (right.saturating_sub(left), bottom.saturating_sub(top));
        if !(1..=4096).contains(&width) || !(1..=4096).contains(&height) {
            return Bitmap::default();
        }
        let mut pixels = vec![0u8; (width * height) as usize];
        // SAFETY: as in `advance`; `pixels` is `width * height` writable bytes and the
        // rows are `width` apart, which is what the library is told.
        unsafe {
            frost_ttf_draw(
                self.state(),
                size,
                glyph as c_int,
                slant,
                pixels.as_mut_ptr(),
                width,
                height,
                width,
            );
        }
        Bitmap { left, top, width: width as u32, height: height as u32, pixels }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font(name: &str) -> Vec<u8> {
        let fonts = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fonts/");
        std::fs::read(format!("{fonts}{name}")).unwrap()
    }

    #[test]
    fn a_font_file_gives_its_glyphs_measures_and_pixels() {
        let face = Face::open(font("DejaVuSans.ttf")).unwrap();
        let (a, v) = (face.glyph('A').unwrap(), face.glyph('V').unwrap());
        assert_eq!(face.glyph('\u{e000}'), None, "a private-use character it does not have");
        let (ascent, descent, gap) = face.line(32.0);
        assert!(ascent > 20.0 && descent < -4.0 && gap >= 0.0, "{ascent} {descent} {gap}");
        assert!((face.advance(32.0, a) - 21.89).abs() < 0.01, "{}", face.advance(32.0, a));
        assert!(face.kern(32.0, a, v) < -1.0, "A and V stand closer: {}", face.kern(32.0, a, v));
        assert_eq!(face.advance(64.0, a), face.advance(32.0, a) * 2.0, "measures scale with the size");

        let drawn = face.draw(32.0, a, 0.0);
        assert_eq!((drawn.left, drawn.top, drawn.width, drawn.height), (0, -24, 22, 24));
        assert_eq!(drawn.pixels.len(), 22 * 24);
        // The apex is in the middle of the top row, and the row under the bar is two legs.
        let row = |y: usize| &drawn.pixels[y * 22..(y + 1) * 22];
        assert_eq!(row(0)[8..14], [0, 76, 84, 84, 67, 0], "the apex, to the byte: {:?}", row(0));
        assert!(row(23)[1] > 128 && row(23)[10] == 0 && row(23)[20] > 128, "{:?}", row(23));
        assert_eq!(face.draw(32.0, a, 0.0), drawn, "drawing is repeatable");
        assert_eq!(
            face.draw(32.0, face.glyph(' ').unwrap(), 0.0),
            Bitmap::default(),
            "a space has no pixels"
        );
    }

    #[test]
    fn a_font_of_our_own_making_draws_its_square_exactly() {
        let face = Face::open(font("Block.ttf")).unwrap();
        assert_eq!((face.glyph('A'), face.glyph('\u{e000}'), face.glyph('B')), (Some(1), Some(1), None));
        assert_eq!(face.line(10.0), (8.0, -2.0, 0.0));
        assert_eq!((face.advance(10.0, 1), face.kern(10.0, 1, 1)), (10.0, 0.0));
        // The square is 100 to 900 across and 0 to 800 up in a 1000 em: at 10 pixels,
        // pixels 1 to 8 across and the 8 rows above the baseline, all fully covered.
        let drawn = face.draw(10.0, 1, 0.0);
        assert_eq!((drawn.left, drawn.top, drawn.width, drawn.height), (1, -8, 8, 8));
        assert!(drawn.pixels.iter().all(|pixel| *pixel == 255), "{:?}", drawn.pixels);
        assert_eq!(face.draw(10.0, 0, 0.0), Bitmap::default(), "its missing-glyph sign draws nothing");
        // Slanted by a quarter, its top is 2 pixels further right: each row is the square
        // moved a quarter pixel more than the row under it.
        let slanted = face.draw(10.0, 1, 0.25);
        assert_eq!((slanted.left, slanted.top, slanted.width, slanted.height), (1, -8, 10, 8));
        let row = |y: usize| &slanted.pixels[y * 10..(y + 1) * 10];
        assert!((200..240).contains(&row(7)[0]) && row(7)[8] < 40 && row(7)[9] == 0, "{:?}", row(7));
        assert!(row(0)[0] == 0 && row(0)[1] < 40 && (200..240).contains(&row(0)[9]), "{:?}", row(0));
        assert!(row(3)[2..8].iter().all(|pixel| *pixel == 255), "{:?}", row(3));
        assert_eq!(face.draw(10.0, 1, 0.25), slanted, "drawing slanted is repeatable");
    }

    #[test]
    fn what_is_not_a_font_is_refused() {
        assert!(Face::open(Vec::new()).is_none());
        assert!(Face::open(b"not a font".to_vec()).is_none());
        assert!(Face::open(b"\x89PNG\r\n\x1a\n and then some more bytes of a picture".to_vec()).is_none());
        // A table directory that names no table.
        assert!(Face::open(vec![0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).is_none());
    }
}
