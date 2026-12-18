//! The engine's one built-in font and how a line of it is laid out.
//!
//! The font was drawn for this engine and is under the engine's licence. It covers the
//! printable ASCII characters, space to `~`. Each glyph is 5 pixels wide and 8 high: 7
//! above the baseline and one row below it for the tails of g, j, p, q and y. It is 760
//! bytes in the program, one byte for each row of each glyph.

use frost_gfx::{Color, Quad};

/// A glyph's width and height in font pixels.
pub(crate) const GLYPH: (u32, u32) = (5, 8);
/// From the left edge of one glyph to the left edge of the next, in font pixels.
const ADVANCE: f32 = 6.0;
/// From the top of one line to the top of the next, in font pixels.
const LINE: f32 = 10.0;
/// Glyphs in one row of the atlas.
const COLUMNS: u32 = 16;
/// One atlas cell: a glyph and one empty pixel to its right and below.
const CELL: (u32, u32) = (GLYPH.0 + 1, GLYPH.1 + 1);
/// The first and last character that has a glyph.
const FIRST: char = ' ';
const LAST: char = '~';

/// Each glyph's rows from the top; in a row, bit 4 is the leftmost pixel.
#[rustfmt::skip]
const GLYPHS: [[u8; 8]; 95] = [
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], // space
    [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04, 0x00], // !
    [0x0a, 0x0a, 0x0a, 0x00, 0x00, 0x00, 0x00, 0x00], // "
    [0x0a, 0x0a, 0x1f, 0x0a, 0x1f, 0x0a, 0x0a, 0x00], // #
    [0x04, 0x0f, 0x14, 0x0e, 0x05, 0x1e, 0x04, 0x00], // $
    [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03, 0x00], // %
    [0x0c, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0d, 0x00], // &
    [0x0c, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00], // '
    [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02, 0x00], // (
    [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08, 0x00], // )
    [0x00, 0x04, 0x15, 0x0e, 0x15, 0x04, 0x00, 0x00], // *
    [0x00, 0x04, 0x04, 0x1f, 0x04, 0x04, 0x00, 0x00], // +
    [0x00, 0x00, 0x00, 0x00, 0x0c, 0x04, 0x08, 0x00], // ,
    [0x00, 0x00, 0x00, 0x1f, 0x00, 0x00, 0x00, 0x00], // -
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x0c, 0x0c, 0x00], // .
    [0x00, 0x01, 0x02, 0x04, 0x08, 0x10, 0x00, 0x00], // /
    [0x0e, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0e, 0x00], // 0
    [0x04, 0x0c, 0x04, 0x04, 0x04, 0x04, 0x0e, 0x00], // 1
    [0x0e, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1f, 0x00], // 2
    [0x1f, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0e, 0x00], // 3
    [0x02, 0x06, 0x0a, 0x12, 0x1f, 0x02, 0x02, 0x00], // 4
    [0x1f, 0x10, 0x1e, 0x01, 0x01, 0x11, 0x0e, 0x00], // 5
    [0x06, 0x08, 0x10, 0x1e, 0x11, 0x11, 0x0e, 0x00], // 6
    [0x1f, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08, 0x00], // 7
    [0x0e, 0x11, 0x11, 0x0e, 0x11, 0x11, 0x0e, 0x00], // 8
    [0x0e, 0x11, 0x11, 0x0f, 0x01, 0x02, 0x0c, 0x00], // 9
    [0x00, 0x0c, 0x0c, 0x00, 0x0c, 0x0c, 0x00, 0x00], // :
    [0x00, 0x0c, 0x0c, 0x00, 0x0c, 0x04, 0x08, 0x00], // ;
    [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02, 0x00], // <
    [0x00, 0x00, 0x1f, 0x00, 0x1f, 0x00, 0x00, 0x00], // =
    [0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08, 0x00], // >
    [0x0e, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04, 0x00], // ?
    [0x0e, 0x11, 0x01, 0x0d, 0x15, 0x15, 0x0e, 0x00], // @
    [0x0e, 0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x00], // A
    [0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x1e, 0x00], // B
    [0x0e, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0e, 0x00], // C
    [0x1c, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1c, 0x00], // D
    [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x1f, 0x00], // E
    [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10, 0x00], // F
    [0x0e, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0f, 0x00], // G
    [0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11, 0x00], // H
    [0x0e, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0e, 0x00], // I
    [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0c, 0x00], // J
    [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11, 0x00], // K
    [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1f, 0x00], // L
    [0x11, 0x1b, 0x15, 0x15, 0x11, 0x11, 0x11, 0x00], // M
    [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x00], // N
    [0x0e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e, 0x00], // O
    [0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10, 0x00], // P
    [0x0e, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0d, 0x00], // Q
    [0x1e, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11, 0x00], // R
    [0x0f, 0x10, 0x10, 0x0e, 0x01, 0x01, 0x1e, 0x00], // S
    [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x00], // T
    [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e, 0x00], // U
    [0x11, 0x11, 0x11, 0x11, 0x11, 0x0a, 0x04, 0x00], // V
    [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0a, 0x00], // W
    [0x11, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x11, 0x00], // X
    [0x11, 0x11, 0x11, 0x0a, 0x04, 0x04, 0x04, 0x00], // Y
    [0x1f, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1f, 0x00], // Z
    [0x0e, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0e, 0x00], // [
    [0x00, 0x10, 0x08, 0x04, 0x02, 0x01, 0x00, 0x00], // backslash
    [0x0e, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0e, 0x00], // ]
    [0x04, 0x0a, 0x11, 0x00, 0x00, 0x00, 0x00, 0x00], // ^
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1f, 0x00], // _
    [0x08, 0x04, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00], // `
    [0x00, 0x00, 0x0e, 0x01, 0x0f, 0x11, 0x0f, 0x00], // a
    [0x10, 0x10, 0x16, 0x19, 0x11, 0x11, 0x1e, 0x00], // b
    [0x00, 0x00, 0x0e, 0x10, 0x10, 0x11, 0x0e, 0x00], // c
    [0x01, 0x01, 0x0d, 0x13, 0x11, 0x11, 0x0f, 0x00], // d
    [0x00, 0x00, 0x0e, 0x11, 0x1f, 0x10, 0x0e, 0x00], // e
    [0x06, 0x09, 0x08, 0x1c, 0x08, 0x08, 0x08, 0x00], // f
    [0x00, 0x00, 0x0f, 0x11, 0x11, 0x0f, 0x01, 0x0e], // g
    [0x10, 0x10, 0x16, 0x19, 0x11, 0x11, 0x11, 0x00], // h
    [0x04, 0x00, 0x0c, 0x04, 0x04, 0x04, 0x0e, 0x00], // i
    [0x02, 0x00, 0x06, 0x02, 0x02, 0x02, 0x12, 0x0c], // j
    [0x10, 0x10, 0x12, 0x14, 0x18, 0x14, 0x12, 0x00], // k
    [0x0c, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0e, 0x00], // l
    [0x00, 0x00, 0x1a, 0x15, 0x15, 0x11, 0x11, 0x00], // m
    [0x00, 0x00, 0x16, 0x19, 0x11, 0x11, 0x11, 0x00], // n
    [0x00, 0x00, 0x0e, 0x11, 0x11, 0x11, 0x0e, 0x00], // o
    [0x00, 0x00, 0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10], // p
    [0x00, 0x00, 0x0f, 0x11, 0x11, 0x0f, 0x01, 0x01], // q
    [0x00, 0x00, 0x16, 0x19, 0x10, 0x10, 0x10, 0x00], // r
    [0x00, 0x00, 0x0e, 0x10, 0x0e, 0x01, 0x1e, 0x00], // s
    [0x08, 0x08, 0x1c, 0x08, 0x08, 0x09, 0x06, 0x00], // t
    [0x00, 0x00, 0x11, 0x11, 0x11, 0x13, 0x0d, 0x00], // u
    [0x00, 0x00, 0x11, 0x11, 0x11, 0x0a, 0x04, 0x00], // v
    [0x00, 0x00, 0x11, 0x11, 0x15, 0x15, 0x0a, 0x00], // w
    [0x00, 0x00, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x00], // x
    [0x00, 0x00, 0x11, 0x11, 0x11, 0x0f, 0x01, 0x0e], // y
    [0x00, 0x00, 0x1f, 0x02, 0x04, 0x08, 0x1f, 0x00], // z
    [0x02, 0x04, 0x04, 0x08, 0x04, 0x04, 0x02, 0x00], // {
    [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x00], // |
    [0x08, 0x04, 0x04, 0x02, 0x04, 0x04, 0x08, 0x00], // }
    [0x00, 0x00, 0x08, 0x15, 0x02, 0x00, 0x00, 0x00], // ~
];

/// The atlas's width and height in pixels.
pub(crate) const ATLAS: (u32, u32) =
    (COLUMNS * CELL.0, GLYPHS.len().div_ceil(COLUMNS as usize) as u32 * CELL.1);

/// The whole font as one picture: white where a glyph has a pixel and clear elsewhere,
/// as RGBA bytes, top row first.
pub(crate) fn atlas() -> Vec<u8> {
    let mut pixels = vec![0; (ATLAS.0 * ATLAS.1 * 4) as usize];
    for (glyph, rows) in GLYPHS.iter().enumerate() {
        let (left, top) = cell(glyph as u32);
        for (y, row) in rows.iter().enumerate() {
            for x in (0..GLYPH.0).filter(|x| row & (0x10 >> x) != 0) {
                let at = (((top + y as u32) * ATLAS.0 + left + x) * 4) as usize;
                pixels[at..at + 4].fill(255);
            }
        }
    }
    pixels
}

/// The top-left pixel of a glyph's cell in the atlas.
fn cell(glyph: u32) -> (u32, u32) {
    (glyph % COLUMNS * CELL.0, glyph / COLUMNS * CELL.1)
}

/// The glyph drawn for a character: its own, or `?` for one the font does not have.
fn glyph(letter: char) -> u32 {
    let letter = if (FIRST..=LAST).contains(&letter) { letter } else { '?' };
    letter as u32 - FIRST as u32
}

/// How a text is placed and drawn.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Style {
    /// The point the text is placed by: `align` of the way along each line, and the
    /// middle of the block's height.
    pub(crate) at: (f32, f32),
    /// Where along a line `at` is: 0 its left end, 0.5 its middle, 1 its right end.
    pub(crate) align: f32,
    /// World units to one font pixel. Less than 1 is drawn as 1.
    pub(crate) size: i32,
    pub(crate) color: Color,
    /// The atlas's position among the images of the draw.
    pub(crate) image: u32,
}

/// How wide one line is, in font pixels.
pub(crate) fn across(line: &str) -> f32 {
    (line.chars().count() as f32 * ADVANCE - (ADVANCE - GLYPH.0 as f32)).max(0.0)
}

/// How wide and how high a text is, in font pixels.
pub(crate) fn extent(text: &str) -> (f32, f32) {
    let lines = text.split('\n').count() as f32;
    (text.split('\n').map(across).fold(0.0, f32::max), lines * LINE - (LINE - GLYPH.1 as f32))
}

/// Lays `text` out, one quad a visible glyph, and gives each to `push`. Lines end at
/// `\n`. Every line's left end and the block's top are moved to a whole unit, so a font
/// pixel covers whole pixels of a frame that has one unit to a pixel.
pub(crate) fn layout(text: &str, style: Style, mut push: impl FnMut(Quad)) {
    let size = style.size.max(1) as f32;
    let height = extent(text).1 * size;
    let top = (style.at.1 + height / 2.0).round();
    for (row, line) in text.split('\n').enumerate() {
        let width = across(line) * size;
        let left = (style.at.0 - style.align * width).round();
        for (column, letter) in line.chars().enumerate().filter(|(_, letter)| *letter != ' ') {
            let (u, v) = cell(glyph(letter));
            let uv = [
                u as f32 / ATLAS.0 as f32,
                v as f32 / ATLAS.1 as f32,
                (u + GLYPH.0) as f32 / ATLAS.0 as f32,
                (v + GLYPH.1) as f32 / ATLAS.1 as f32,
            ];
            let x = left + (column as f32 * ADVANCE + GLYPH.0 as f32 / 2.0) * size;
            let y = top - (row as f32 * LINE + GLYPH.1 as f32 / 2.0) * size;
            push(Quad {
                image: Some(style.image),
                uv,
                ..Quad::flat(x, y, GLYPH.0 as f32 * size, GLYPH.1 as f32 * size, style.color)
            });
        }
    }
}

/// Moves each letter of the engine's own font (a quad of `image`, not turned) so that its
/// left and top edges lie on whole pixels of a picture `size` pixels that shows `seen`.
/// The font is drawn pixel for pixel, never smoothed: a letter whose edge lies half a
/// pixel in (a text of size 2 in a picture half the frame's size) puts every pixel's
/// middle on the line between two font pixels, where which of the two is drawn is the
/// rounding's say, and strokes drop out or are drawn twice. A letter already on whole
/// pixels is left as it is, to the bit.
pub(crate) fn on_whole_pixels(quads: &mut [Quad], image: u32, seen: frost_gfx::Camera, size: (u32, u32)) {
    let per = (size.0 as f32 / (seen.right - seen.left), size.1 as f32 / (seen.top - seen.bottom));
    if !(per.0.is_finite() && per.1.is_finite()) || per.0 == 0.0 || per.1 == 0.0 {
        return;
    }
    // How far to move an edge, in the camera's units, to put it on a whole pixel.
    let to_whole = |edge: f32, from: f32, per: f32| {
        let at = (edge - from) * per;
        let off = at.round() - at;
        if off.abs() < 1.0 / 64.0 {
            0.0
        } else {
            off / per
        }
    };
    for quad in quads.iter_mut().filter(|quad| quad.image == Some(image) && quad.rotation == 0.0) {
        quad.x += to_whole(quad.x - quad.w / 2.0, seen.left, per.0);
        quad.y += to_whole(quad.y + quad.h / 2.0, seen.bottom, per.1);
    }
}

/// A place in the atlas a glyph's pixel covers whole (the middle of `#`'s third row's
/// first): a quad of the font that reads only there is solid, so a backdrop behind letters
/// is drawn by the same picture as they are, in the same draw.
#[cfg(feature = "timings")]
pub(crate) fn solid() -> [f32; 4] {
    let (left, top) = cell(glyph('#'));
    let (u, v) = ((left as f32 + 0.5) / ATLAS.0 as f32, (top as f32 + 2.5) / ATLAS.1 as f32);
    [u, v, u, v]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text of size 2 in a picture half its frame's size: a font pixel is one of the
    /// picture's, and each letter is moved the half pixel that puts it on them.
    #[test]
    fn a_letter_between_pixels_is_moved_onto_whole_ones_and_one_on_them_is_left() {
        let seen = frost_gfx::Camera::pixels(960.0, 540.0);
        let style =
            |x: f32| Style { at: (x, 101.0), align: 0.0, size: 2, color: Color::rgb(0xffffff), image: 0 };
        let mut quads = Vec::new();
        layout("AB", style(301.0), |quad| quads.push(quad));
        let other = Quad { image: Some(7), ..quads[0] };
        quads.push(other);
        let before = quads.clone();
        on_whole_pixels(&mut quads, 0, seen, (480, 270));
        for (quad, was) in quads.iter().zip(&before).take(2) {
            let (left, top) = ((quad.x - quad.w / 2.0) / 2.0, (quad.y + quad.h / 2.0) / 2.0);
            assert_eq!((left.fract(), top.fract()), (0.0, 0.0), "{quad:?}");
            assert!((quad.x - was.x).abs() == 1.0 && (quad.y - was.y).abs() <= 1.0, "half a pixel: {quad:?}");
            assert_eq!((quad.w, quad.h, quad.uv), (was.w, was.h, was.uv));
        }
        assert_eq!(quads[1].x - quads[0].x, before[1].x - before[0].x, "the letters keep their spacing");
        assert_eq!(quads[2], other, "another picture's quad is not a letter");
        // On whole pixels already (the same text two units along), and at the frame's size.
        let mut whole = Vec::new();
        layout("AB", style(300.0), |quad| whole.push(Quad { y: quad.y + 1.0, ..quad }));
        let was = whole.clone();
        on_whole_pixels(&mut whole, 0, seen, (480, 270));
        assert_eq!(whole, was);
        on_whole_pixels(&mut whole, 0, seen, (960, 540));
        assert_eq!(whole, was);
    }

    /// A glyph as the atlas holds it, `#` for a pixel.
    fn drawn(letter: char) -> Vec<String> {
        let (pixels, (left, top)) = (atlas(), cell(glyph(letter)));
        let lit = |x: u32, y: u32| pixels[(((top + y) * ATLAS.0 + left + x) * 4 + 3) as usize] == 255;
        (0..CELL.1).map(|y| (0..CELL.0).map(|x| if lit(x, y) { '#' } else { '.' }).collect()).collect()
    }

    #[test]
    fn the_atlas_holds_each_glyph_in_its_cell_with_a_clear_edge() {
        assert_eq!(ATLAS, (96, 54));
        assert_eq!(atlas().len(), 96 * 54 * 4);
        let seven =
            ["#####.", "....#.", "...#..", "..#...", ".#....", ".#....", ".#....", "......", "......"];
        assert_eq!(drawn('7'), seven);
        let tail = ["......", "......", ".####.", "#...#.", "#...#.", ".####.", "....#.", ".###..", "......"];
        assert_eq!(drawn('g'), tail);
        assert!(drawn(' ').iter().all(|row| row == "......"));
        assert_eq!(drawn('\u{e9}'), drawn('?'), "a character with no glyph is drawn as a question mark");
        // Every pixel is white and opaque, or clear.
        assert!(atlas().as_chunks::<4>().0.iter().all(|pixel| *pixel == [255; 4] || *pixel == [0; 4]));
    }

    fn quads(text: &str, at: (f32, f32), align: f32, size: i32) -> Vec<Quad> {
        let mut out = Vec::new();
        layout(text, Style { at, align, size, color: Color::rgb(0xffffff), image: 3 }, |quad| out.push(quad));
        out
    }

    #[test]
    fn a_line_is_placed_by_its_alignment_on_whole_units() {
        // "10" at size 2 is 11 font pixels, 22 units wide and 16 high.
        let left = quads("10", (100.0, 50.0), 0.0, 2);
        assert_eq!(left.len(), 2);
        assert_eq!((left[0].x, left[0].y, left[0].w, left[0].h), (105.0, 50.0, 10.0, 16.0));
        assert_eq!(left[1].x, 117.0);
        assert_eq!(left[0].image, Some(3));
        let middle = quads("10", (100.0, 50.0), 0.5, 2);
        assert_eq!(middle[0].x, 94.0, "the line's 22 units are centred on 100");
        let right = quads("10", (100.0, 50.0), 1.0, 2);
        assert_eq!(right[1].x + 5.0, 100.0, "the last glyph ends at 100");
        // A place between units is moved to a whole one.
        assert_eq!(quads("1", (10.4, 20.3), 0.0, 1)[0].x, 12.5);
    }

    #[test]
    fn lines_stack_downwards_and_spaces_draw_nothing() {
        let two = quads("a b\nc", (0.0, 0.0), 0.0, 1);
        assert_eq!(two.len(), 3);
        // Two lines are 18 font pixels high, centred on y = 0: tops at 9 and -1.
        assert_eq!((two[0].y, two[1].y, two[2].y), (5.0, 5.0, -5.0));
        assert_eq!((two[0].x, two[1].x, two[2].x), (2.5, 14.5, 2.5));
        assert!(quads("", (0.0, 0.0), 0.5, 1).is_empty());
        assert_eq!(quads("x", (0.0, 0.0), 0.0, 0)[0].w, 5.0, "a size below 1 is 1");
    }

    #[test]
    fn a_glyph_s_part_of_the_atlas_is_its_five_by_eight_pixels() {
        // "!" is the second glyph: cell 1 of row 0.
        let uv = quads("!", (0.0, 0.0), 0.0, 1)[0].uv;
        assert_eq!(uv, [6.0 / 96.0, 0.0, 11.0 / 96.0, 8.0 / 54.0]);
    }
}
