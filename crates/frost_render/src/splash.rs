//! "Made with Coldwave": what an exported player shows for a moment before the game's first
//! step. The engine's mark (the ring cut by the horizon) and its name on the brand's dark
//! ground; then the whole of it gives way to the game's first frame, which is under it.
//! No picture is shipped for it: the shapes are drawn here, by coverage, into one picture
//! at the screen's own pixel size, so it is sharp on any phone. Nothing of the world is read
//! or written: it is the player's picture, as the touch controls are, laid out inside the
//! safe area and covering the whole screen.
//!
//! How it moves is `splash/horizon.rs`: one function of the seconds since it began and of
//! how much of it still covers the game, drawing with a [`Pen`] (quads cut from the one
//! picture, or flat). It reads nothing else and keeps nothing between pictures.

use frost_gfx::{Camera, Color, Filter, GfxError, Quad};

use crate::{Renderer, Shown};

mod horizon;

/// Where a splash stands: `seconds` since it began, which places its parts, and `shown`,
/// how much of it covers the game (1 all of it, 0 none: the cross-fade into the game).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splash {
    /// Seconds since it began.
    pub seconds: f32,
    /// How much of it covers the game, 0 to 1.
    pub shown: f32,
}

/// The seconds by which every part of the splash has come in: the player holds it a
/// little after this, still, before it gives way.
pub const SPLASH_IN: f32 = horizon::IN;

/// The brand's colours. The mark and the name: Ice. "MADE WITH": Mist.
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
    /// A soft round spot: a mote, a glint, a halo.
    Dot,
    /// A soft band, clear at its top and bottom, full across.
    Glow,
    /// A line's light: a soft band that fades out to both its ends.
    Beam,
    /// Grain: a fixed noise, one pixel of it to a pixel of the screen, added faintly over
    /// a gradient so it never bands.
    Grain,
}

const PARTS: [Part; 9] = [
    Part::Arc,
    Part::Blade,
    Part::Echo,
    Part::Word,
    Part::Made,
    Part::Dot,
    Part::Glow,
    Part::Beam,
    Part::Grain,
];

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

/// How much of the tracking each gap between two letters takes back, so that letters
/// spaced wide still look evenly spaced: an open side (the L's, the C's), or two
/// diagonals that lean the same way (A and V), already holds space.
const WORD_KERN: [f32; 7] = [-0.12, 0.0, -0.30, -0.10, -0.22, -0.30, -0.15];
const MADE_KERN: [f32; 7] = [-0.15, -0.10, 0.0, 0.0, -0.08, -0.12, -0.15];

impl Part {
    /// The rectangle it is drawn from: left, top, right, bottom, y down. The mark's in its
    /// 512-unit square (the ring's middle at 256, 256), the words' in the letters' units,
    /// the soft parts' a unit square.
    fn bounds(self) -> [f32; 4] {
        match self {
            Part::Arc => [66.0, 66.0, 446.0, 234.0],
            Part::Blade => [22.0, 247.0, 490.0, 265.0],
            Part::Echo => [66.0, 278.0, 446.0, 446.0],
            Part::Word => [-1.0, -2.0, WORD_WIDE + 1.0, 102.0],
            Part::Made => [-1.0, -2.0, MADE_WIDE + 1.0, 102.0],
            Part::Dot | Part::Glow | Part::Beam | Part::Grain => [0.0, 0.0, 1.0, 1.0],
        }
    }

    /// The letters of a line of words, and where each starts.
    fn letters(self) -> &'static [(char, f32)] {
        match self {
            Part::Word => &WORD,
            Part::Made => &MADE,
            _ => &[],
        }
    }

    /// What each gap between its letters takes back of a tracking.
    fn kerns(self) -> &'static [f32] {
        match self {
            Part::Word => &WORD_KERN,
            Part::Made => &MADE_KERN,
            _ => &[],
        }
    }

    /// Whether the point `x`, `y` of its units is inside it.
    fn inside(self, x: f32, y: f32) -> bool {
        let ring = |inner: f32, outer: f32| {
            let far = (x - 256.0).powi(2) + (y - 256.0).powi(2);
            far >= inner * inner && far <= outer * outer
        };
        let line = || {
            self.letters()
                .iter()
                .any(|&(letter, at)| x >= at - 2.0 && x <= at + 120.0 && cut(letter, x - at, y))
        };
        match self {
            Part::Arc => y <= 234.0 && ring(128.0, 190.0),
            Part::Blade => {
                let along = (x - 256.0) / 234.0;
                along.abs() <= 1.0 && (y - 256.0).abs() <= 8.0 * (1.0 - along * along)
            }
            Part::Echo => y >= 278.0 && ring(168.0, 190.0),
            Part::Word | Part::Made => line(),
            Part::Dot | Part::Glow | Part::Beam | Part::Grain => false,
        }
    }

    /// How much of the pixel whose middle is `u`, `v` (fractions of the part, top down)
    /// a soft part covers, 0 to 1; None for a part drawn by its edges.
    fn soft(self, u: f32, v: f32) -> Option<f32> {
        match self {
            Part::Dot => {
                let far = ((u - 0.5).powi(2) + (v - 0.5).powi(2)) * 4.0;
                Some((1.0 - far).max(0.0).powi(2))
            }
            Part::Glow => Some(across(v)),
            Part::Beam => Some((1.0 - (2.0 * u - 1.0).powi(2)).max(0.0).powf(1.6) * across(v)),
            Part::Grain => Some(noise((u * GRAIN) as u32 + (v * GRAIN) as u32 * GRAIN as u32)),
            _ => None,
        }
    }
}

/// A soft band's cover `v` of the way across it: a bell, clear at both sides.
fn across(v: f32) -> f32 {
    (-((v - 0.5) / 0.18).powi(2)).exp()
}

/// The grain's side, in pixels.
const GRAIN: f32 = 256.0;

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

/// How wide a letter is, in its units.
fn wide(letter: char) -> f32 {
    match letter {
        'C' => 94.0,
        'O' => 96.0,
        'L' => 52.0,
        'D' => 80.0,
        'W' | 'M' => 118.0,
        'A' | 'V' => 68.0,
        'E' => 54.0,
        'I' => 13.0,
        'T' => 64.0,
        'H' => 65.0,
        _ => 0.0,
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
        let (gap, made, between, word) = (ring * 0.27, Self::made_cap(ring), ring * 0.10, ring * 0.16);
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
            Part::Dot | Part::Glow | Part::Beam | Part::Grain => 1.0,
        }
    }

    /// A part's size in the picture, in whole pixels. The soft parts are one size at any
    /// screen: they are only ever stretched.
    fn size(&self, part: Part) -> (u32, u32) {
        match part {
            Part::Dot => (48, 48),
            Part::Glow => (4, 64),
            Part::Beam => (256, 16),
            Part::Grain => (GRAIN as u32, GRAIN as u32),
            _ => {
                let [left, top, right, bottom] = part.bounds();
                let scale = self.scale(part);
                (((right - left) * scale).ceil() as u32, ((bottom - top) * scale).ceil() as u32)
            }
        }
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
                    let soft = part.soft((px as f32 + 0.5) / w as f32, (py as f32 + 0.5) / h as f32);
                    let quick = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
                    let cover = if let Some(soft) = soft {
                        (soft * 255.0).round() as u8
                    } else if let Some(all) = Some(quick.map(|(fx, fy)| at(px, py, fx, fy)))
                        .filter(|quick| quick.iter().all(|&inside| inside == quick[0]))
                    {
                        if all[0] {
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

    /// Where a part of the mark or the words stands on the screen when whole: its left and
    /// top edge in pixels from the screen's bottom-left, on whole pixels.
    fn standing(&self, part: Part) -> (f32, f32) {
        let ([left, top, ..], scale) = (part.bounds(), self.scale(part));
        let (wide, _) = self.size(part);
        match part {
            Part::Word => ((self.middle.0 - wide as f32 / 2.0).round(), self.word_top + 2.0 * scale),
            Part::Made => ((self.middle.0 - wide as f32 / 2.0).round(), self.made_top + 2.0 * scale),
            _ => {
                // The mark's square around the ring's middle, y up.
                let (x, y) = (self.middle.0 + (left - 256.0) * scale, self.middle.1 - (top - 256.0) * scale);
                (x.round(), y.round())
            }
        }
    }
}

/// `t` from `from` to `to` as 0 to 1.
fn along(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

/// A number from 0 to 1 that only `n` gives: the same on every machine, every picture.
fn noise(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// How a quad is coloured: `colour` at `alpha`, `add` how much it adds its light instead
/// of covering (0 covers, 1 adds).
#[derive(Clone, Copy, Debug)]
struct Ink {
    colour: u32,
    alpha: f32,
    add: f32,
}

impl Ink {
    /// Covering what is behind by `alpha`.
    const fn over(colour: u32, alpha: f32) -> Self {
        Self { colour, alpha, add: 0.0 }
    }

    /// Adding its light to what is behind.
    const fn light(colour: u32, alpha: f32) -> Self {
        Self { colour, alpha, add: 1.0 }
    }
}

/// Where a part of the mark or the words stands: grown `scale` times (across, up) about
/// the ring's middle, then moved `lift` pixels (right, up).
#[derive(Clone, Copy, Debug)]
struct Pose {
    scale: (f32, f32),
    lift: (f32, f32),
}

/// What every style draws with: the screen `size` pixels (from its bottom-left, y up),
/// the `layout` of the mark and the words on it, and quads added over everything, each a
/// piece of the splash's picture or a flat colour.
struct Pen<'a> {
    quads: &'a mut Vec<Quad>,
    seen: Camera,
    per: (f32, f32),
    picture: u32,
    layout: &'a Layout,
    size: (f32, f32),
}

impl Pen<'_> {
    /// The ring's diameter and middle, in pixels.
    fn ring(&self) -> (f32, (f32, f32)) {
        (self.layout.ring, self.layout.middle)
    }

    /// One quad, `size` pixels about `centre`, turned `turn` radians, filled by `ink` and,
    /// with `cut` (left, top, right, bottom in the picture's pixels), that piece of the
    /// picture.
    fn quad(&mut self, centre: (f32, f32), size: (f32, f32), turn: f32, ink: Ink, cut: Option<[f32; 4]>) {
        let alpha = ink.alpha.clamp(0.0, 1.0);
        if alpha <= 0.002 || size.0 < 0.25 || size.1 < 0.25 {
            return;
        }
        let colour = Color { a: (alpha * 255.0).round() as u8, ..Color::rgb(ink.colour) };
        let quad = Quad::flat(
            self.seen.left + centre.0 * self.per.0,
            self.seen.bottom + centre.1 * self.per.1,
            size.0 * self.per.0.abs(),
            size.1 * self.per.1.abs(),
            colour,
        );
        let (wide, tall) = self.layout.picture();
        let image = cut.map(|_| self.picture);
        let uv = cut.map_or(quad.uv, |[l, t, r, b]| {
            [l / wide as f32, t / tall as f32, r / wide as f32, b / tall as f32]
        });
        self.quads.push(Quad { rotation: turn, image, uv, add: ink.add, ..quad });
    }

    /// A flat rectangle from `left`, `bottom` to `right`, `top`.
    fn flat(&mut self, [left, bottom, right, top]: [f32; 4], ink: Ink) {
        self.quad(((left + right) / 2.0, (bottom + top) / 2.0), (right - left, top - bottom), 0.0, ink, None);
    }

    /// The whole screen, flat.
    fn ground(&mut self, ink: Ink) {
        self.flat([0.0, 0.0, self.size.0, self.size.1], ink);
    }

    /// A soft part, the piece `rows` (top, bottom, fractions of it) of it, `size` pixels
    /// about `centre`, turned `turn`.
    fn soft(
        &mut self,
        part: Part,
        rows: (f32, f32),
        centre: (f32, f32),
        size: (f32, f32),
        turn: f32,
        ink: Ink,
    ) {
        let ((x0, y0), (w, h)) = (self.layout.place(part), self.layout.size(part));
        let (x0, y0, w, h) = (x0 as f32, y0 as f32, w as f32, h as f32);
        // Half a pixel in from the sides, so the soft band never samples its pad.
        let cut = [x0 + 0.5, y0 + rows.0 * h, x0 + w - 0.5, y0 + rows.1 * h];
        self.quad(centre, size, turn, ink, Some(cut));
    }

    /// The grain over the whole screen, one of its pixels to one of the screen's, its light
    /// added at `alpha`.
    fn grain(&mut self, alpha: f32) {
        let (columns, rows) = ((self.size.0 / GRAIN).ceil() as u32, (self.size.1 / GRAIN).ceil() as u32);
        for row in 0..rows {
            for column in 0..columns {
                let centre = ((column as f32 + 0.5) * GRAIN, (row as f32 + 0.5) * GRAIN);
                self.soft(Part::Grain, (0.0, 1.0), centre, (GRAIN, GRAIN), 0.0, Ink::light(0xffffff, alpha));
            }
        }
    }

    /// The part's rectangle on the screen, posed: left, top, width, height, in pixels.
    fn rect(&self, part: Part, pose: Pose) -> [f32; 4] {
        let (left, top) = self.layout.standing(part);
        let (w, h) = self.layout.size(part);
        let (mx, my) = self.layout.middle;
        let (sx, sy) = pose.scale;
        let left = mx + (left - mx) * sx + pose.lift.0;
        let top = my + (top - my) * sy + pose.lift.1;
        [left, top, w as f32 * sx, h as f32 * sy]
    }

    /// The piece `cut` (left, top, right, bottom, fractions of the part, top down) of a
    /// part of the mark or the words, where it stands in `pose`.
    fn piece(&mut self, part: Part, cut: [f32; 4], pose: Pose, ink: Ink) {
        let [left, top, w, h] = self.rect(part, pose);
        let ((x0, y0), (pw, ph)) = (self.layout.place(part), self.layout.size(part));
        let (x0, y0, pw, ph) = (x0 as f32, y0 as f32, pw as f32, ph as f32);
        let [l, t, r, b] = cut;
        let centre = (left + (l + r) / 2.0 * w, top - (t + b) / 2.0 * h);
        let size = ((r - l) * w, (b - t) * h);
        self.quad(centre, size, 0.0, ink, Some([x0 + l * pw, y0 + t * ph, x0 + r * pw, y0 + b * ph]));
    }

    /// A part of the mark or the words, whole, where it stands in `pose`.
    fn part(&mut self, part: Part, pose: Pose, ink: Ink) {
        self.piece(part, [0.0, 0.0, 1.0, 1.0], pose, ink);
    }

    /// A line of words letter by letter, `track` more capitals between letters than it is
    /// set with, less what each gap takes back (it stays centred), each letter drawn as `each` says from its place and the
    /// number of letters: its ink and how far it is moved, or None for not drawn.
    fn letters(
        &mut self,
        part: Part,
        track: f32,
        pose: Pose,
        mut each: impl FnMut(usize, usize) -> Option<(Ink, (f32, f32))>,
    ) {
        let letters = part.letters();
        let [left, right] = [part.bounds()[0], part.bounds()[2]];
        let cap = 100.0 * self.layout.scale(part) * pose.scale.0;
        let count = letters.len();
        // Each letter is cut halfway across the gaps beside it, clear of its neighbours.
        let gap = |n: usize| {
            let (letter, at) = letters[n];
            (at + wide(letter) + letters[n + 1].1) / 2.0
        };
        let added = |n: usize| part.kerns()[..n].iter().map(|kern| track * (1.0 + kern) * cap).sum::<f32>();
        let whole = added(count - 1);
        for n in 0..count {
            let from = if n == 0 { left } else { gap(n - 1) };
            let to = if n + 1 == count { right } else { gap(n) };
            let Some((ink, (dx, dy))) = each(n, count) else { continue };
            let spread = added(n) - whole / 2.0;
            let cut = [(from - left) / (right - left), 0.0, (to - left) / (right - left), 1.0];
            let moved = Pose { lift: (pose.lift.0 + spread + dx, pose.lift.1 + dy), ..pose };
            self.piece(part, cut, moved, ink);
        }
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

    /// Adds the splash's quads over everything, across the whole target `seen` (`size`
    /// pixels), as its style draws it at `splash`, laid out by `layout`.
    pub(crate) fn draw_splash(
        &mut self,
        seen: Camera,
        size: (u32, u32),
        layout: &Layout,
        splash: Splash,
        picture: u32,
    ) {
        draw(&mut self.quads, seen, size, layout, splash, picture);
    }
}

/// The splash's quads at `splash` over a target `seen`, `size` pixels.
fn draw(
    quads: &mut Vec<Quad>,
    seen: Camera,
    size: (u32, u32),
    layout: &Layout,
    splash: Splash,
    picture: u32,
) {
    let (width, height) = (size.0 as f32, size.1 as f32);
    let per = ((seen.right - seen.left) / width, (seen.top - seen.bottom) / height);
    let mut pen = Pen { quads, seen, per, picture, layout, size: (width, height) };
    horizon::draw(&mut pen, splash.seconds.max(0.0), splash.shown.clamp(0.0, 1.0));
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
        // The soft parts: full in their middle, clear at their rim.
        let ((x0, y0), (w, h)) = (layout.place(Part::Dot), layout.size(Part::Dot));
        assert!(alpha(&picture, x0 + w / 2, y0 + h / 2) > 240 && alpha(&picture, x0, y0) == 0);
        let ((x0, y0), (_, h)) = (layout.place(Part::Glow), layout.size(Part::Glow));
        assert!(alpha(&picture, x0 + 1, y0 + h / 2) > 240 && alpha(&picture, x0 + 1, y0) < 3);
    }

    /// The splash's quads at `seconds` covering by `shown` on a screen `size` pixels.
    fn drawn(size: (u32, u32), seconds: f32, shown: f32) -> Vec<Quad> {
        let (w, h) = (size.0 as f32, size.1 as f32);
        let seen = Camera { left: 0.0, right: w, bottom: 0.0, top: h };
        let layout = Layout::on(w, h, [0.0; 4]);
        let mut quads = Vec::new();
        draw(&mut quads, seen, size, &layout, Splash { seconds, shown }, 1);
        quads
    }

    /// The pixels a quad fills: what of its box is on the screen, the box of a turned one
    /// round it.
    fn on_screen(quad: &Quad, (width, height): (u32, u32)) -> f32 {
        let (cos, sin) = (quad.rotation.cos().abs(), quad.rotation.sin().abs());
        let half = ((quad.w * cos + quad.h * sin) / 2.0, (quad.w * sin + quad.h * cos) / 2.0);
        let across = ((quad.x + half.0).min(width as f32) - (quad.x - half.0).max(0.0)).max(0.0);
        let up = ((quad.y + half.1).min(height as f32) - (quad.y - half.1).max(0.0)).max(0.0);
        (across * up).min(quad.w * quad.h)
    }

    #[test]
    fn it_is_cheap_and_draws_nothing_once_it_has_given_way() {
        // Its most quads and its most pixels filled, in screens, at any moment.
        let (hold, fade) = horizon::LENGTH;
        let (mut most, mut cover) = (0, 0.0f32);
        for size in [(1920, 1080), (1080, 2340)] {
            for n in 0..=((hold + fade) * 30.0) as u32 {
                let seconds = n as f32 / 30.0;
                let gone = ((seconds - hold) / fade).clamp(0.0, 1.0);
                let shown = 1.0 - gone * gone * (3.0 - 2.0 * gone);
                let quads = drawn(size, seconds, shown);
                let area: f32 = quads.iter().map(|quad| on_screen(quad, size)).sum();
                most = most.max(quads.len());
                cover = cover.max(area / (size.0 * size.1) as f32);
            }
            assert!(drawn(size, hold + fade, 0.0).is_empty(), "{size:?}: gone");
        }
        println!("at most {most} quads, {cover:4.2} screens of pixels");
        assert!(most <= 100 && cover < 5.0, "{most} quads, {cover} screens");
    }

    #[test]
    fn it_shows_the_mark_whole_once_it_has_come_in() {
        // Some quad of the heavy arc's picture is drawn near full, near the hold's end.
        let layout = Layout::on(1920.0, 1080.0, [0.0; 4]);
        let (tall, top) = (layout.picture().1 as f32, layout.place(Part::Arc).1 as f32);
        let arc = top / tall..(top + layout.size(Part::Arc).1 as f32) / tall;
        assert!(SPLASH_IN < horizon::LENGTH.0, "it holds still a moment before it fades");
        let quads = drawn((1920, 1080), SPLASH_IN, 1.0);
        let whole =
            quads.iter().any(|quad| quad.image.is_some() && arc.contains(&quad.uv[1]) && quad.color.a > 200);
        assert!(whole);
    }
}
