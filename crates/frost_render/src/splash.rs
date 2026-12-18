//! "Made with Coldwave": what an exported player shows for a moment before the game's first
//! step. The engine's mark (the ring cut by the horizon) on the brand's dark ground: the
//! horizon line draws out from its middle, the heavy arc rises out of it, its lighter echo
//! sinks below it, and the words come up beneath; then the whole of it fades and the game's
//! first frame is under it. No picture is shipped for it: the shapes are drawn here, by
//! coverage, into one picture at the screen's own pixel size, so it is sharp on any phone.
//! Nothing of the world is read or written: it is the player's picture, as the touch
//! controls are, laid out inside the safe area and covering the whole screen.

use frost_gfx::{Camera, Color, Filter, GfxError, Quad};

use crate::{Renderer, Shown};

/// Where a splash stands: `seconds` since it began, which places its parts, and `shown`,
/// how much of it covers the game (1 all of it, 0 none: the cross-fade into the game).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splash {
    /// Seconds since it began.
    pub seconds: f32,
    /// How much of it covers the game, 0 to 1.
    pub shown: f32,
}

/// The seconds by which every part has come in: the player holds it a little after this.
pub const SPLASH_IN: f32 = 1.08;

/// The ground: the brand's Ink. The mark and the name: Ice. "MADE WITH": Mist.
const GROUND: u32 = 0x0a0e13;
const ICE: u32 = 0xd3e5ee;
const MIST: u32 = 0x93a9b9;

/// The name the picture is handed to the renderer under; no file of a game can have it.
const NAME: &str = "\u{0}splash";

/// Space between the parts in the picture, in pixels, so that sampling one never reads
/// its neighbour.
const PAD: u32 = 2;

/// A part of the art, each cut from the picture by itself so it can move on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// The heavy arc above the horizon.
    Arc,
    /// The horizon: a blade that tapers to nothing at both ends.
    Blade,
    /// The light arc below it, the echo.
    Echo,
    /// "COLDWAVE".
    Word,
    /// "MADE WITH".
    Made,
}

const PARTS: [Part; 5] = [Part::Arc, Part::Blade, Part::Echo, Part::Word, Part::Made];

/// The letters of the two lines and where each starts, in the letters' units (a capital is
/// 100 high, y down). The name is the brand's wordmark with its plain O, as it is set
/// beside the mark; "MADE WITH" is set in the same cuts, spaced wide.
const WORD: [(char, f32); 8] = [
    ('C', 0.0),
    ('O', 101.5),
    ('L', 221.5),
    ('D', 290.5),
    ('W', 386.5),
    ('A', 507.5),
    ('V', 578.5),
    ('E', 661.5),
];
const WORD_WIDE: f32 = 715.5;
const MADE: [(char, f32); 8] = [
    ('M', 0.0),
    ('A', 174.0),
    ('D', 298.0),
    ('E', 434.0),
    ('W', 638.0),
    ('I', 812.0),
    ('T', 881.0),
    ('H', 1001.0),
];
const MADE_WIDE: f32 = 1066.0;

impl Part {
    /// The rectangle it is drawn from: left, top, right, bottom, y down. The mark's in its
    /// 512-unit square (the ring's middle at 256, 256), the words' in the letters' units.
    fn bounds(self) -> [f32; 4] {
        match self {
            Part::Arc => [66.0, 66.0, 446.0, 234.0],
            Part::Blade => [22.0, 247.0, 490.0, 265.0],
            Part::Echo => [66.0, 278.0, 446.0, 446.0],
            Part::Word => [-1.0, -2.0, WORD_WIDE + 1.0, 102.0],
            Part::Made => [-1.0, -2.0, MADE_WIDE + 1.0, 102.0],
        }
    }

    /// Whether the point `x`, `y` of its units is inside it.
    fn inside(self, x: f32, y: f32) -> bool {
        let ring = |inner: f32, outer: f32| {
            let far = (x - 256.0).powi(2) + (y - 256.0).powi(2);
            far >= inner * inner && far <= outer * outer
        };
        let line = |letters: &[(char, f32)]| {
            letters.iter().any(|&(letter, at)| x >= at - 2.0 && x <= at + 120.0 && cut(letter, x - at, y))
        };
        match self {
            Part::Arc => y <= 234.0 && ring(128.0, 190.0),
            Part::Blade => {
                let along = (x - 256.0) / 234.0;
                along.abs() <= 1.0 && (y - 256.0).abs() <= 8.0 * (1.0 - along * along)
            }
            Part::Echo => y >= 278.0 && ring(168.0, 190.0),
            Part::Word => line(&WORD),
            Part::Made => line(&MADE),
        }
    }
}

/// Whether `x`, `y` is inside the letter, in its own units (a capital 100 high from its
/// top-left, y down): the cuts of the brand's wordmark, and M, I, T and H in its grammar.
fn cut(letter: char, x: f32, y: f32) -> bool {
    let oval = |middle: f32, wide: f32, tall: f32| {
        ((x - middle) / wide).powi(2) + ((y - 50.0) / tall).powi(2) <= 1.0
    };
    let rect =
        |left: f32, top: f32, right: f32, bottom: f32| x >= left && x <= right && y >= top && y <= bottom;
    match letter {
        'C' => {
            // The opening on the right is cut by two nearly level lines.
            let top = 17.5 - 0.1057 * (x - 70.2);
            oval(47.0, 47.0, 51.5) && !oval(47.0, 34.0, 44.5) && !(x > 47.0 && y > top && y < 100.0 - top)
        }
        'O' => oval(48.0, 48.0, 51.5) && !oval(48.0, 35.0, 44.5),
        'D' => {
            let bowl = |wide: f32, tall: f32| {
                x > 30.0 && ((x - 30.0) / wide).powi(2) + ((y - 50.0) / tall).powi(2) <= 1.0
            };
            (rect(0.0, 0.0, 30.0, 100.0) || bowl(50.0, 50.0))
                && !(rect(13.0, 8.0, 30.0, 92.0) || bowl(37.0, 42.0))
        }
        'L' => {
            within(&[(0.0, 0.0), (13.0, 0.0), (13.0, 92.0), (49.0, 92.0), (52.0, 100.0), (0.0, 100.0)], x, y)
        }
        'W' => within(&W, x, y),
        // The W stood on its head.
        'M' => within(&W, x, 100.0 - y),
        'A' => within(
            &[(34.0, -1.5), (68.0, 100.0), (55.5, 100.0), (31.0, 26.9), (6.5, 100.0), (0.0, 100.0)],
            x,
            y,
        ),
        'V' => {
            within(&[(0.0, 0.0), (12.5, 0.0), (37.0, 73.1), (61.5, 0.0), (68.0, 0.0), (34.0, 101.5)], x, y)
        }
        'E' => within(&E, x, y),
        'I' => rect(0.0, 0.0, 13.0, 100.0),
        'T' => rect(0.0, 0.0, 64.0, 8.0) || rect(25.5, 0.0, 38.5, 100.0),
        'H' => rect(0.0, 0.0, 13.0, 100.0) || rect(52.0, 0.0, 65.0, 100.0) || rect(13.0, 46.0, 52.0, 54.0),
        _ => false,
    }
}

const W: [(f32, f32); 10] = [
    (0.0, 0.0),
    (12.5, 0.0),
    (37.0, 73.1),
    (62.0, -1.5),
    (87.0, 73.1),
    (111.5, 0.0),
    (118.0, 0.0),
    (84.0, 101.5),
    (59.0, 26.9),
    (34.0, 101.5),
];
const E: [(f32, f32); 12] = [
    (0.0, 0.0),
    (51.0, 0.0),
    (54.0, 8.0),
    (13.0, 8.0),
    (13.0, 46.0),
    (43.0, 46.0),
    (45.0, 54.0),
    (13.0, 54.0),
    (13.0, 92.0),
    (51.0, 92.0),
    (54.0, 100.0),
    (0.0, 100.0),
];

/// Whether a point is inside a polygon, by the even-odd rule.
fn within(corners: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut inside = false;
    let mut before = corners[corners.len() - 1];
    for &(cx, cy) in corners {
        let (bx, by) = before;
        if (cy > y) != (by > y) && x < bx + (y - by) / (cy - by) * (cx - bx) {
            inside = !inside;
        }
        before = (cx, cy);
    }
    inside
}

/// How the splash sits on a screen `width` by `height` pixels whose safe area is `safe`
/// pixels in from its left, top, right and bottom: the ring's diameter and middle, and the
/// top of each line of words, in pixels from the bottom-left. One block, the mark over
/// "MADE WITH" over the name, a little above the middle of the safe area and as large as
/// fits it quietly, at any shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout {
    pub(crate) ring: f32,
    pub(crate) middle: (f32, f32),
    pub(crate) made_top: f32,
    pub(crate) word_top: f32,
}

impl Layout {
    pub(crate) fn on(width: f32, height: f32, [left, top, right, bottom]: [f32; 4]) -> Self {
        let (wide, tall) = ((width - left - right).max(1.0), (height - top - bottom).max(1.0));
        // The ring, whole numbers of pixels, so the picture is drawn for it one to one.
        let ring = (tall * 0.30).min(wide * 0.36).max(24.0).round();
        let (gap, made, between, word) = (ring * 0.30, Self::made_cap(ring), ring * 0.09, ring * 0.16);
        let block = ring + gap + made + between + word;
        let across = (left + wide / 2.0).round();
        let block_top = (bottom + tall / 2.0 + tall * 0.02 + block / 2.0).round();
        // The ring's middle: its top is the top of the block.
        let middle = (across, block_top - ring / 2.0);
        let made_top = (block_top - ring - gap).round();
        let word_top = (made_top - made - between).round();
        Self { ring, middle, made_top, word_top }
    }

    /// The height of a capital of "MADE WITH": small, and never under 9 pixels.
    fn made_cap(ring: f32) -> f32 {
        (ring * 0.055).max(9.0)
    }

    /// Pixels to a unit of a part.
    fn scale(&self, part: Part) -> f32 {
        match part {
            Part::Arc | Part::Blade | Part::Echo => self.ring / 380.0,
            Part::Word => self.ring * 0.16 / 100.0,
            Part::Made => Self::made_cap(self.ring) / 100.0,
        }
    }

    /// A part's size in the picture, in whole pixels.
    fn size(&self, part: Part) -> (u32, u32) {
        let [left, top, right, bottom] = part.bounds();
        let scale = self.scale(part);
        (((right - left) * scale).ceil() as u32, ((bottom - top) * scale).ceil() as u32)
    }

    /// The picture's size: the parts one under another, with [`PAD`] around each.
    fn picture(&self) -> (u32, u32) {
        let wide = PARTS.iter().map(|&part| self.size(part).0).max().unwrap_or(1) + 2 * PAD;
        let tall = PARTS.iter().map(|&part| self.size(part).1 + PAD).sum::<u32>() + PAD;
        (wide, tall)
    }

    /// Where a part is in the picture: its left and top pixel.
    fn place(&self, part: Part) -> (u32, u32) {
        let above: u32 =
            PARTS.iter().take_while(|&&other| other != part).map(|&other| self.size(other).1 + PAD).sum();
        (PAD, PAD + above)
    }

    /// The picture: white, each pixel's alpha how much of it the art covers (sixteen
    /// samples where the edge passes, one look where it does not).
    pub(crate) fn pixels(&self) -> (u32, u32, Vec<u8>) {
        let (wide, tall) = self.picture();
        let mut pixels = vec![0u8; (wide * tall * 4) as usize];
        for chunk in pixels.as_chunks_mut::<4>().0 {
            chunk[..3].fill(255);
        }
        for part in PARTS {
            let ([left, top, ..], scale) = (part.bounds(), self.scale(part));
            let ((x0, y0), (w, h)) = (self.place(part), self.size(part));
            let at = |px: u32, py: u32, fx: f32, fy: f32| {
                part.inside(left + (px as f32 + fx) / scale, top + (py as f32 + fy) / scale)
            };
            for py in 0..h {
                for px in 0..w {
                    let quick = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]
                        .map(|(fx, fy)| at(px, py, fx, fy));
                    let cover = if quick.iter().all(|&inside| inside == quick[0]) {
                        if quick[0] {
                            255
                        } else {
                            0
                        }
                    } else {
                        let samples = (0..16).filter(|n| {
                            at(px, py, (n % 4) as f32 / 4.0 + 0.125, (n / 4) as f32 / 4.0 + 0.125)
                        });
                        (samples.count() * 255 / 16) as u8
                    };
                    pixels[(((y0 + py) * wide + x0 + px) * 4 + 3) as usize] = cover;
                }
            }
        }
        (wide, tall, pixels)
    }

    /// Where a part stands on the screen when whole: its left and top edge in pixels from
    /// the screen's bottom-left, on whole pixels.
    fn standing(&self, part: Part) -> (f32, f32) {
        let ([left, top, ..], scale) = (part.bounds(), self.scale(part));
        let (wide, _) = self.size(part);
        match part {
            Part::Arc | Part::Blade | Part::Echo => {
                // The mark's square around the ring's middle, y up.
                let unit = |x: f32, y: f32| {
                    (self.middle.0 + (x - 256.0) * scale, self.middle.1 - (y - 256.0) * scale)
                };
                let (x, y) = unit(left, top);
                (x.round(), y.round())
            }
            Part::Word => ((self.middle.0 - wide as f32 / 2.0).round(), self.word_top + 2.0 * scale),
            Part::Made => ((self.middle.0 - wide as f32 / 2.0).round(), self.made_top + 2.0 * scale),
        }
    }
}

/// `t` from `from` to `to` as 0 to 1.
fn along(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

/// Fast, then settling: a cubic ease out.
fn settle(p: f32) -> f32 {
    1.0 - (1.0 - p).powi(3)
}

/// Each part's state at `seconds`: how much of it is out (0 to 1), and its opacity.
/// The horizon draws out from its middle, the arc rises out of it, the echo sinks below
/// it a little after, lighter at first, and the two lines of words come up last.
fn timeline(part: Part, seconds: f32) -> (f32, f32) {
    let t = seconds;
    match part {
        Part::Blade => (settle(along(t, 0.0, 0.45)), along(t, 0.0, 0.12)),
        Part::Arc => (settle(along(t, 0.18, 0.70)), 1.0),
        Part::Echo => (settle(along(t, 0.42, 0.92)), 0.5 + 0.5 * along(t, 0.42, 1.08)),
        Part::Made => (settle(along(t, 0.62, 1.0)), along(t, 0.62, 1.0)),
        Part::Word => (settle(along(t, 0.70, SPLASH_IN)), along(t, 0.70, SPLASH_IN)),
    }
}

impl Renderer {
    /// What a draw needs for the splash `shown` asks for, on a target `size` pixels: its
    /// state, its layout and its picture's place among the pictures. None for no splash.
    pub(crate) fn splash_ready(
        &mut self,
        size: (u32, u32),
        shown: Shown<'_>,
    ) -> Result<Option<(Splash, Layout, u32)>, GfxError> {
        let Some(splash) = shown.splash else { return Ok(None) };
        let layout = Layout::on(size.0 as f32, size.1 as f32, shown.safe.map(|side| side as f32));
        Ok(Some((splash, layout, self.splash_picture(&layout)?)))
    }

    /// The splash's picture's place among the pictures, drawn for `layout`: drawn again
    /// when the screen's size makes it another size.
    pub(crate) fn splash_picture(&mut self, layout: &Layout) -> Result<u32, GfxError> {
        let wanted = layout.picture();
        if let Some(&at) = self.named.get(NAME) {
            let picture = &self.pictures[at as usize];
            if (picture.width, picture.height) == wanted {
                return Ok(at);
            }
        }
        let (wide, tall, pixels) = layout.pixels();
        self.set_image(NAME, wide, tall, pixels)?;
        let at = self.named[NAME];
        self.pictures[at as usize].fixed = true;
        self.pictures[at as usize].filter = Filter::Linear;
        Ok(at)
    }

    /// Adds the splash's quads over everything: its ground over the whole target `seen`
    /// (`size` pixels) and its parts as `splash` says, laid out by `layout`.
    pub(crate) fn draw_splash(
        &mut self,
        seen: Camera,
        size: (u32, u32),
        layout: &Layout,
        splash: Splash,
        picture: u32,
    ) {
        let (width, height) = (size.0 as f32, size.1 as f32);
        let per = ((seen.right - seen.left) / width, (seen.top - seen.bottom) / height);
        let shown = splash.shown.clamp(0.0, 1.0);
        let tint = |hex: u32, alpha: f32| Color {
            a: (alpha.clamp(0.0, 1.0) * shown * 255.0).round() as u8,
            ..Color::rgb(hex)
        };
        let middle = ((seen.left + seen.right) / 2.0, (seen.bottom + seen.top) / 2.0);
        let ground = Quad::flat(
            middle.0,
            middle.1,
            (seen.right - seen.left).abs(),
            (seen.top - seen.bottom).abs(),
            tint(GROUND, 1.0),
        );
        self.quads.push(ground);
        let (atlas_w, atlas_h) = layout.picture();
        for part in PARTS {
            let (out, alpha) = timeline(part, splash.seconds);
            if out <= 0.0 || alpha <= 0.0 {
                continue;
            }
            let ((x0, y0), (w, h)) = (layout.place(part), layout.size(part));
            let (mut left, mut top) = layout.standing(part);
            let (mut wide, mut tall, mut rows) = (w as f32, h as f32, (0.0, 1.0));
            let mut colour = ICE;
            match part {
                // Out from its middle.
                Part::Blade => {
                    left += wide * (1.0 - out) / 2.0;
                    wide *= out;
                }
                // Out of the horizon: its top first, its foot on the cut.
                Part::Arc => {
                    top -= tall * (1.0 - out);
                    tall *= out;
                    rows = (0.0, out);
                }
                // Below the horizon: its foot first, its top on the cut.
                Part::Echo => {
                    tall *= out;
                    rows = (1.0 - out, 1.0);
                }
                // Up into place from a little below.
                Part::Made | Part::Word => {
                    top -= (1.0 - out) * layout.ring * 0.03;
                    colour = if part == Part::Made { MIST } else { ICE };
                }
            }
            if wide < 0.5 || tall < 0.5 {
                continue;
            }
            let uv = [
                x0 as f32 / atlas_w as f32,
                (y0 as f32 + rows.0 * h as f32) / atlas_h as f32,
                (x0 + w) as f32 / atlas_w as f32,
                (y0 as f32 + rows.1 * h as f32) / atlas_h as f32,
            ];
            let (x, y) = (seen.left + (left + wide / 2.0) * per.0, seen.bottom + (top - tall / 2.0) * per.1);
            let quad = Quad::flat(x, y, wide * per.0.abs(), tall * per.1.abs(), tint(colour, alpha));
            self.quads.push(Quad { image: Some(picture), uv, ..quad });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha((wide, _, pixels): &(u32, u32, Vec<u8>), x: u32, y: u32) -> u8 {
        pixels[((y * wide + x) * 4 + 3) as usize]
    }

    #[test]
    fn the_mark_is_a_ring_cut_by_a_blade_that_tapers_to_nothing() {
        // The heavy arc's crest, its open middle, the cut below it, the echo's foot.
        assert!(
            Part::Arc.inside(256.0, 100.0)
                && !Part::Arc.inside(256.0, 200.0)
                && !Part::Arc.inside(80.0, 240.0)
        );
        assert!(
            Part::Echo.inside(256.0, 440.0)
                && !Part::Echo.inside(256.0, 420.0)
                && !Part::Echo.inside(80.0, 270.0)
        );
        assert!(
            Part::Blade.inside(256.0, 256.0)
                && Part::Blade.inside(256.0, 263.0)
                && !Part::Blade.inside(486.0, 257.0)
        );
        // The heavy arc is heavier than the echo: 62 units against 22.
        let band = |part: Part| (0..512).filter(|&y| part.inside(256.0, y as f32 + 0.5)).count();
        assert_eq!((band(Part::Arc), band(Part::Echo)), (62, 22));
    }

    #[test]
    fn every_letter_is_drawn_and_the_c_is_open_on_the_right() {
        for (letter, _) in WORD.iter().chain(&MADE) {
            let inked = (0..120 * 100)
                .filter(|n| cut(*letter, (n % 120) as f32 + 0.5, (n / 120) as f32 + 0.5))
                .count();
            assert!(inked > 600, "{letter}: {inked}");
        }
        assert!(cut('C', 4.0, 50.0) && !cut('C', 90.0, 50.0) && cut('C', 70.0, 12.0));
        assert!(cut('O', 92.0, 50.0) && !cut('O', 48.0, 50.0));
        assert!(cut('M', 2.0, 99.0) && !cut('M', 2.0, 1.0), "the W on its head");
    }

    #[test]
    fn the_block_fits_inside_the_safe_area_at_any_shape() {
        let screens = [
            (2532.0, 1170.0, [141.0, 0.0, 141.0, 63.0]),
            (1920.0, 1080.0, [0.0; 4]),
            (1170.0, 2532.0, [0.0, 141.0, 0.0, 102.0]),
            (1024.0, 768.0, [0.0; 4]),
            (960.0, 540.0, [0.0; 4]),
            (320.0, 180.0, [0.0; 4]),
        ];
        for (width, height, safe) in screens {
            let layout = Layout::on(width, height, safe);
            let [left, top, right, bottom] = safe;
            let (wide, _) = layout.size(Part::Blade);
            let (word_wide, word_tall) = layout.size(Part::Word);
            let block_top = layout.middle.1 + layout.ring / 2.0;
            let block_bottom = layout.word_top - word_tall as f32;
            assert!(block_top <= height - top && block_bottom >= bottom, "{width}x{height}: {layout:?}");
            assert!(layout.middle.0 - wide as f32 / 2.0 >= left, "{width}x{height}");
            assert!(
                layout.middle.0 + (wide.max(word_wide)) as f32 / 2.0 <= width - right,
                "{width}x{height}"
            );
            // Centred across the safe area, to a pixel.
            assert!((layout.middle.0 - (left + (width - left - right) / 2.0)).abs() <= 0.5);
        }
    }

    #[test]
    fn the_picture_holds_every_part_apart_with_soft_edges() {
        let layout = Layout::on(1920.0, 1080.0, [0.0; 4]);
        let picture = layout.pixels();
        let (wide, tall, _) = &picture;
        assert_eq!((*wide, *tall), layout.picture());
        // The arc's crest is solid, its middle clear; some pixel of its edge is partly covered.
        let ((x0, y0), (w, h)) = (layout.place(Part::Arc), layout.size(Part::Arc));
        assert_eq!(alpha(&picture, x0 + w / 2, y0 + 2), 255);
        assert_eq!(alpha(&picture, x0 + w / 2, y0 + h - 2), 0);
        let soft = (0..w).map(|x| alpha(&picture, x0 + x, y0 + h / 3)).filter(|&a| a > 0 && a < 255).count();
        assert!(soft >= 2, "{soft}");
        // The pad between two parts is clear.
        let below = layout.place(Part::Blade).1;
        assert!((0..*wide).all(|x| alpha(&picture, x, below - 1) == 0));
    }

    #[test]
    fn the_parts_come_in_one_after_another_and_are_all_in_by_the_end() {
        assert_eq!(timeline(Part::Blade, 0.0), (0.0, 0.0));
        assert_eq!(timeline(Part::Arc, 0.1).0, 0.0, "the arc waits for the line");
        assert!(timeline(Part::Arc, 0.4).0 > 0.0 && timeline(Part::Echo, 0.4).0 == 0.0);
        assert_eq!(timeline(Part::Word, 0.6), (0.0, 0.0));
        for part in PARTS {
            assert_eq!(timeline(part, SPLASH_IN), (1.0, 1.0), "{part:?}");
        }
    }
}
