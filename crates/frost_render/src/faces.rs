//! Text in a game's own fonts: text styles, each a size and a chain of font files, the
//! glyphs drawn so far, and the laying out of a text into quads.
//!
//! A glyph is drawn the first time a text shows it, into a *page*: a square picture of
//! white pixels whose alpha is the glyph's coverage, which the quads of every text then
//! take their parts from. Pages fill up shelf by shelf and are never rearranged, so a
//! glyph's place holds for as long as its style does.
//!
//! A text is laid out once ([`Faces::lay`]) and then drawn layer by layer from what was
//! laid ([`Faces::emit`]); measuring lays it out without drawing a glyph. A text drawn is
//! laid out into a place of its own ([`Faces::lay_kept`]) and kept there for the frames
//! after, laid again only when what it is laid from changed: a still label costs no laying
//! out, a ticking clock its own text. Its markup
//! (`runs.rs`) changes the colour, size or style of a run of it and puts icons on its
//! lines.

use std::collections::HashMap;

use frost_gfx::{Color, Filter, Quad, Shape, ShapeKind};

use crate::runs::{self, Mark};
use crate::ttf::Face;
use crate::{FontError, Picture};

/// The side of a page, in pixels.
pub(crate) const PAGE: u32 = 512;
/// The largest size a style may have, in pixels to the em: a glyph then fits a page.
pub(crate) const LARGEST: u32 = 200;
/// The most pixels to the em a style's fields are kept at when it is drawn larger than its
/// size ([`Faces::fit`]): past it a field is enlarged by the device, and stays sharp.
pub(crate) const FINEST: u32 = 128;
/// The most pixels a field reaches from a glyph's edge when it is kept finer than its
/// style: what a page holds of a large glyph is mostly the glyph.
const REACH_FINE: u32 = 2 * crate::field::REACH;

/// What a text style is made of, beside its font files.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    /// The height of the em, in pixels: 4 to 200.
    pub size: u32,
    /// How many pixels out from a glyph's edge its distance field reaches, 1 to 16; 0
    /// keeps glyphs as coverage, the same pixels on every device at their own size. As
    /// a field a glyph is sharp at any size, and a text in the style can have an
    /// `Outline` and a soft `Shadow`, each within this reach.
    pub field: u32,
    /// How far a glyph's top leans right, in parts of its height: -1 to 1, 0.2 for an
    /// italic (about 11 degrees). The glyph's outline is sheared, then drawn.
    pub slant: f32,
    /// Room added between two letters, in ems: -0.5 to 2.
    pub spacing: f32,
    /// From one baseline to the next, in times the font's own: 0.5 to 4.
    pub line: f32,
}

impl TextStyle {
    /// A style of `size` pixels to the em whose glyphs are kept as coverage, upright,
    /// set as the font sets them.
    pub const fn sized(size: u32) -> Self {
        Self { size, field: 0, slant: 0.0, spacing: 0.0, line: 1.0 }
    }
}

/// One glyph: its font and number, how far the pen moves after it, and once it is
/// drawn, where it is on a page and where that goes from the pen.
#[derive(Clone, Copy, Debug)]
struct Glyph {
    /// Which font of the chain it came from, and its number there.
    face: u8,
    index: u32,
    advance: f32,
    /// Whether it is on a page yet: a glyph only measured is not.
    drawn: bool,
    /// The page's place among the renderer's pictures, the glyph's left, top, width and
    /// height on it. A width of 0: nothing to draw (a space).
    page: u32,
    part: [u32; 4],
    /// The top-left corner from the pen's place on the baseline, y downwards.
    left: i32,
    top: i32,
}

/// A text style: fonts tried in order for each character, at one size.
#[derive(Debug)]
struct Style {
    name: String,
    size: f32,
    /// How far its glyphs' distance fields reach, in pixels; 0: coverage.
    field: u32,
    /// A field's pixels to a pixel of the style's size ([`Faces::fit`]): the most times its
    /// size a text in it is drawn, so that a small style drawn large keeps its thin strokes
    /// and corners. 1 for coverage, and for a style drawn no larger than its size.
    fine: u32,
    /// The slant's shear, and the spacing in pixels.
    slant: f32,
    spacing: f32,
    faces: Vec<Face>,
    /// Whole pixels above the baseline, below it, and from one baseline to the next.
    ascent: f32,
    descent: f32,
    line: f32,
    glyphs: HashMap<char, Glyph>,
    kerns: HashMap<(u8, u32, u32), f32>,
}

impl Style {
    /// How many pixels of its page its fields reach, a field of `reach` kept [`Style::fine`].
    fn reach(&self, reach: u32) -> u32 {
        match self.fine {
            1 => reach,
            fine => (reach * fine).min(REACH_FINE),
        }
    }
}

/// A page being filled: the next free place on the current shelf, and the shelf's height.
#[derive(Debug)]
struct Page {
    picture: u32,
    at: (u32, u32),
    shelf: u32,
}

/// How a run of a text looks: its style, its size in times the text's, and its colour
/// (None: the text's).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    style: usize,
    size: f32,
    color: Option<Color>,
}

/// What a laid out text shows: a glyph, or an icon (the bytes of its name in the text,
/// and its width and height in pixels of the text's size).
#[derive(Clone, Copy, Debug)]
enum Shown {
    Glyph(Glyph),
    Icon { name: (u32, u32), w: f32, h: f32 },
}

/// One thing a laid out text shows, the pen's place before it along its line in pixels
/// of the text's size, and its run.
#[derive(Clone, Copy, Debug)]
struct Item {
    shown: Shown,
    pen: f32,
    run: Run,
}

/// A laid out line: where its items end in the laid items, how wide it is, and in whole
/// pixels of the text's size, how far it reaches above its baseline, below it, and from
/// its baseline to where the next line's reach begins.
#[derive(Clone, Copy, Debug)]
struct Line {
    to: usize,
    width: f32,
    ascent: f32,
    descent: f32,
    under: f32,
}

/// A text laid out and kept for the frames after it ([`Faces::lay_kept`]): what it was
/// laid from (the words, the style, the width it is broken to and whether with an
/// ellipsis, the glyphs' places as of [`Faces::era`]), the words broken, and what it laid.
#[derive(Debug, Default)]
struct Kept {
    era: u32,
    style: Option<usize>,
    said: String,
    wrap: Option<(f32, bool)>,
    broken: String,
    items: Vec<Item>,
    lines: Vec<Line>,
}

/// Every text style of a game and the pages their glyphs are on.
#[derive(Debug, Default)]
pub(crate) struct Faces {
    styles: Vec<Style>,
    pages: Vec<Page>,
    /// The page that takes the next glyph; those before it are full.
    filling: usize,
    /// The pictures and atlas frames an icon can name, with their width and height.
    icons: HashMap<String, (f32, f32)>,
    /// The text laid out last, and the runs open while laying it. Kept between texts.
    items: Vec<Item>,
    lines: Vec<Line>,
    runs: Vec<Run>,
    /// Each style's [`Style::fine`] as a frame's texts ask it ([`Faces::want`]).
    wanted: Vec<u32>,
    /// The texts drawn, laid out and kept, by the place each asks ([`Faces::lay_kept`]).
    kept: Vec<Kept>,
    /// Counts what a kept text's layout depends on beside its own words and style: the
    /// glyphs' places on the pages ([`Faces::forget`]) and the icons' sizes. A kept text
    /// laid in another era is laid again.
    era: u32,
}

/// The pictures a text's glyphs are drawn into, and the list of those changed; None
/// to measure a text without drawing a glyph.
pub(crate) type Pages<'a> = Option<(&'a mut Vec<Picture>, &'a mut Vec<u32>)>;

/// Which of a text's layers is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layer {
    /// In the place's colour, the edge soft by `Place::edge.1`.
    Shadow,
    /// In the place's colour, the edge moved out by `Place::edge.0`: only what is in a
    /// style kept as fields.
    Outline,
    /// In each run's colour, and the icons.
    Letters,
}

/// How a text is placed and drawn, as for the built-in font.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    pub(crate) at: (f32, f32),
    pub(crate) align: f32,
    /// World units to one pixel of the style's size. Less than 1 is drawn as 1.
    pub(crate) size: i32,
    pub(crate) color: Color,
    /// For a style kept as fields: how far out the letters' edge is drawn, and over
    /// how much it is soft, in world units. `(0.0, 0.0)` is the letters themselves.
    pub(crate) edge: (f32, f32),
    pub(crate) layer: Layer,
}

/// What [`Faces::emit`] gives: a glyph's quad, or where an icon goes (its name, and a
/// quad of its place and colour, with no picture).
pub(crate) enum Laid<'t> {
    Glyph(Quad),
    Icon(&'t str, Quad),
}

impl Faces {
    /// The style of that name.
    pub(crate) fn find(&self, name: &str) -> Option<usize> {
        self.styles.iter().position(|style| style.name == name)
    }

    /// Adds a style, or replaces the one of that name: `files` are font files, tried in
    /// order for each character. Every glyph drawn so far is forgotten, of every style:
    /// the pages start empty again, in `pictures`, and `stale` names them.
    pub(crate) fn set(
        &mut self,
        name: &str,
        made: TextStyle,
        files: Vec<Vec<u8>>,
        pictures: &mut [Picture],
        stale: &mut Vec<u32>,
    ) -> Result<(), FontError> {
        let TextStyle { size, field, slant, spacing, line } = made;
        if !(4..=LARGEST).contains(&size) {
            return Err(FontError::Size { style: name.to_owned(), size });
        }
        if field > crate::field::REACH {
            return Err(FontError::Field { style: name.to_owned(), field });
        }
        for (key, value, range) in
            [("slant", slant, -1.0..=1.0), ("spacing", spacing, -0.5..=2.0), ("line", line, 0.5..=4.0)]
        {
            if !range.contains(&value) {
                return Err(FontError::Setting { style: name.to_owned(), key, value: value.to_string() });
            }
        }
        let mut faces = Vec::new();
        for (at, file) in files.into_iter().enumerate() {
            faces.push(Face::open(file).ok_or_else(|| FontError::NotAFont { style: name.to_owned(), at })?);
        }
        if faces.is_empty() || faces.len() > 8 {
            return Err(FontError::Chain { style: name.to_owned(), fonts: faces.len() });
        }
        let size = size as f32;
        let (ascent, descent, gap) = faces[0].line(size);
        let (ascent, descent) = (ascent.round(), (-descent).round());
        let style = Style {
            name: name.to_owned(),
            size,
            field,
            fine: 1,
            slant,
            spacing: spacing * size,
            faces,
            ascent,
            descent,
            line: ((ascent + descent + gap.round()) * line).round(),
            glyphs: HashMap::new(),
            kerns: HashMap::new(),
        };
        match self.find(name) {
            Some(at) => self.styles[at] = style,
            None => self.styles.push(style),
        }
        self.forget(pictures, stale, false);
        Ok(())
    }

    /// Forgets every glyph drawn so far, of every style: the pages start empty again, in
    /// `pictures`, and `stale` names them; the next text shown draws its glyphs afresh.
    /// With `let_go`, every page but the first also gives its pixels back, here and on
    /// the device once it is handed the page again, and takes them anew when a glyph is
    /// next drawn on it ([`Faces::room`]): what a phone short of memory asks for. The
    /// answer is the bytes given back, both places counted.
    pub(crate) fn forget(&mut self, pictures: &mut [Picture], stale: &mut Vec<u32>, let_go: bool) -> usize {
        self.era = self.era.wrapping_add(1);
        for style in &mut self.styles {
            style.glyphs.clear();
        }
        self.filling = 0;
        let mut freed = 0;
        for (at, page) in self.pages.iter_mut().enumerate() {
            let picture = &mut pictures[page.picture as usize];
            (page.at, page.shelf) = ((0, 0), 0);
            if let_go && at > 0 {
                freed += 2 * picture.pixels.len().saturating_sub(4);
                (picture.width, picture.height, picture.pixels) = (1, 1, vec![0; 4]);
            } else {
                picture.pixels.fill(0);
            }
            if !stale.contains(&page.picture) {
                stale.push(page.picture);
            }
        }
        freed
    }

    /// Starts a frame's asks of [`Faces::want`]: every style at 1.
    pub(crate) fn want_none(&mut self) {
        self.wanted.clear();
        self.wanted.resize(self.styles.len(), 1);
    }

    /// Asks that `style` be kept at least `fine` ([`Faces::fit`]) this frame.
    pub(crate) fn want(&mut self, style: usize, fine: u32) {
        if let Some(wanted) = self.wanted.get_mut(style) {
            *wanted = (*wanted).max(fine);
        }
    }

    /// Fits every style to what the frame's texts asked: a style drawn larger than before,
    /// or no longer, is drawn again.
    pub(crate) fn fit_wanted(&mut self, pictures: &mut [Picture], stale: &mut Vec<u32>) {
        for style in 0..self.wanted.len().min(self.styles.len()) {
            self.fit(style, self.wanted[style], pictures, stale);
        }
    }

    /// Has a style kept as fields keep its glyphs at `fine` of the field's pixels to one
    /// of its own ([`Style::fine`], from 1 up to what keeps its em to [`FINEST`] pixels):
    /// changed, every glyph is drawn again, as [`Faces::forget`] says.
    pub(crate) fn fit(&mut self, style: usize, fine: u32, pictures: &mut [Picture], stale: &mut Vec<u32>) {
        let known = &self.styles[style];
        let most = (FINEST / known.size as u32).max(1);
        let fine = fine.clamp(1, most);
        if known.field == 0 || known.fine == fine {
            return;
        }
        self.styles[style].fine = fine;
        self.forget(pictures, stale, false);
    }

    /// Lets an icon name the picture or atlas frame `name`, of `width` by `height`
    /// pixels.
    pub(crate) fn icon(&mut self, name: String, width: f32, height: f32) {
        self.era = self.era.wrapping_add(1);
        self.icons.insert(name, (width, height));
    }

    /// Forgets the icons of an atlas's frames, `ATLAS:` and the frame's name.
    pub(crate) fn forget_frames(&mut self, atlas: &str) {
        self.era = self.era.wrapping_add(1);
        self.icons.retain(|name, _| name.strip_prefix(atlas).is_none_or(|rest| !rest.starts_with(':')));
    }

    /// The glyph of a character in a style, measured. It is not drawn.
    fn known(&mut self, style: usize, character: char) -> Glyph {
        let known = &mut self.styles[style];
        if let Some(glyph) = known.glyphs.get(&character) {
            return *glyph;
        }
        // The first font of the chain that has the character; none has: the first
        // font's own sign for a missing glyph.
        let found = known.faces.iter().enumerate().find_map(|(at, face)| Some((at, face.glyph(character)?)));
        let (at, index) = found.unwrap_or((0, 0));
        let advance = known.faces[at].advance(known.size, index);
        let glyph =
            Glyph { face: at as u8, index, advance, drawn: false, page: 0, part: [0; 4], left: 0, top: 0 };
        known.glyphs.insert(character, glyph);
        glyph
    }

    /// The glyph of a character in a style, drawn now if no text showed it before.
    fn glyph(
        &mut self,
        style: usize,
        character: char,
        pictures: &mut Vec<Picture>,
        stale: &mut Vec<u32>,
    ) -> Glyph {
        let mut glyph = self.known(style, character);
        if glyph.drawn {
            return glyph;
        }
        let known = &self.styles[style];
        let face = &known.faces[glyph.face as usize];
        // As coverage, or as a field made from the glyph drawn larger.
        let bitmap = match known.field {
            0 => face.draw(known.size, glyph.index, known.slant),
            reach => {
                // Measured at least twice finer still when kept finer than its style, so
                // that an edge of a large letter is not a stair of the field's own pixels.
                let size = known.size * known.fine as f32;
                let finer = crate::field::finer(size).max(if known.fine > 1 { 2 } else { 1 });
                let larger = face.draw(size * finer as f32, glyph.index, known.slant);
                crate::field::field(&larger, finer, known.reach(reach))
            }
        };
        (glyph.drawn, glyph.left, glyph.top) = (true, bitmap.left, bitmap.top);
        if bitmap.width > 0 && bitmap.width < PAGE && bitmap.height < PAGE {
            let (width, height) = (bitmap.width, bitmap.height);
            let (page, x, y) = self.room(width, height, pictures);
            let pixels = &mut pictures[page as usize].pixels;
            for (row, line) in bitmap.pixels.chunks_exact(bitmap.width as usize).enumerate() {
                let start = (((y + row as u32) * PAGE + x) * 4) as usize;
                for (pixel, coverage) in pixels[start..].as_chunks_mut::<4>().0.iter_mut().zip(line) {
                    *pixel = [255, 255, 255, *coverage];
                }
            }
            (glyph.page, glyph.part) = (page, [x, y, bitmap.width, bitmap.height]);
            if !stale.contains(&page) {
                stale.push(page);
            }
        }
        self.styles[style].glyphs.insert(character, glyph);
        glyph
    }

    /// A free place of `width` by `height` pixels with a clear pixel around it: the
    /// page's picture and the place's left and top. Opens a shelf or a page as needed.
    fn room(&mut self, width: u32, height: u32, pictures: &mut Vec<Picture>) -> (u32, u32, u32) {
        loop {
            let Some(page) = self.pages.get_mut(self.filling) else {
                // Glyphs are drawn at their own size or larger, and blended when larger.
                pictures.push(Picture {
                    width: PAGE,
                    height: PAGE,
                    pixels: vec![0; (PAGE * PAGE * 4) as usize],
                    filter: Filter::Linear,
                    fixed: true,
                    levels: Vec::new(),
                    model: false,
                    texels: frost_gfx::Texels::Rgba8,
                    alpha: Vec::new(),
                    cooked: false,
                });
                self.pages.push(Page { picture: pictures.len() as u32 - 1, at: (0, 0), shelf: 0 });
                continue;
            };
            // A page that gave its pixels back takes them again.
            let picture = &mut pictures[page.picture as usize];
            if picture.width != PAGE {
                (picture.width, picture.height) = (PAGE, PAGE);
                picture.pixels = vec![0; (PAGE * PAGE * 4) as usize];
            }
            if page.at.0 + width + 1 > PAGE {
                page.at = (0, page.at.1 + page.shelf);
                page.shelf = 0;
            }
            if page.at.1 + height < PAGE {
                let place = (page.picture, page.at.0, page.at.1);
                page.at.0 += width + 1;
                page.shelf = page.shelf.max(height + 1);
                return place;
            }
            self.filling += 1;
        }
    }

    /// Lays out `text`, written in `style`, from its byte `from` (the runs opened before
    /// it are open), into the laid items and lines: a line a `\n`. With `pictures`, its
    /// glyphs are drawn too, ready for [`Faces::emit`]; without, it is only measured.
    pub(crate) fn lay(&mut self, style: usize, text: &str, from: usize, mut pictures: Pages<'_>) {
        let (mut items, mut lines, mut runs) = (
            std::mem::take(&mut self.items),
            std::mem::take(&mut self.lines),
            std::mem::take(&mut self.runs),
        );
        items.clear();
        lines.clear();
        runs.clear();
        runs.push(Run { style, size: 1.0, color: None });
        for mark in runs::marks(&text[..from]) {
            self.open(mark, &mut runs);
        }
        // The pen, the item before (to kern with), and the reach of the line so far.
        let (mut pen, mut before) = (0.0f32, None::<Item>);
        let mut reach = None::<(f32, f32, f32)>;
        let mut at = from;
        for mark in runs::marks(&text[from..]) {
            let run = *runs.last().expect("a text's own run is never closed");
            let letters = match mark {
                Mark::Letters(letters) => letters,
                Mark::Icon(name) => {
                    let start = at + "<icon=".len();
                    at += name.len() + "<icon=>".len();
                    let Some(&(width, height)) = self.icons.get(name) else { continue };
                    let known = &self.styles[run.style];
                    let h = known.ascent * run.size;
                    let w = if height > 0.0 { h * width / height } else { 0.0 };
                    if before.is_some() {
                        pen += known.spacing * run.size;
                    }
                    let shown = Shown::Icon { name: (start as u32, (start + name.len()) as u32), w, h };
                    before = Some(Item { shown, pen, run });
                    items.extend(before);
                    reach = Some(self.reach(reach, run));
                    pen += w;
                    continue;
                }
                mark => {
                    at += mark_length(&text[at..]);
                    self.open(mark, &mut runs);
                    continue;
                }
            };
            at += letters.len();
            for character in letters.chars() {
                if character == '\n' {
                    let (ascent, descent, under) = reach.unwrap_or_else(|| self.reach(None, run));
                    lines.push(Line { to: items.len(), width: pen, ascent, descent, under });
                    (pen, before, reach) = (0.0, None, None);
                    continue;
                }
                if character.is_control() {
                    continue;
                }
                let glyph = match pictures.as_mut() {
                    Some((pictures, stale)) => self.glyph(run.style, character, pictures, stale),
                    None => self.known(run.style, character),
                };
                if let Some(previous) = before {
                    let known = &mut self.styles[run.style];
                    pen += known.spacing * run.size;
                    // Two glyphs of one font in one run are kerned.
                    let last = match previous.shown {
                        Shown::Glyph(last) if last.face == glyph.face && previous.run == run => Some(last),
                        _ => None,
                    };
                    if let Some(last) = last {
                        let (face, size) = (&known.faces[glyph.face as usize], known.size);
                        let pair = (glyph.face, last.index, glyph.index);
                        let kern = known
                            .kerns
                            .entry(pair)
                            .or_insert_with(|| face.kern(size, last.index, glyph.index));
                        pen += *kern * run.size;
                    }
                }
                before = Some(Item { shown: Shown::Glyph(glyph), pen, run });
                items.extend(before);
                reach = Some(self.reach(reach, run));
                pen += glyph.advance * run.size;
            }
        }
        let run = *runs.last().expect("a text's own run is never closed");
        let (ascent, descent, under) = reach.unwrap_or_else(|| self.reach(None, run));
        lines.push(Line { to: items.len(), width: pen, ascent, descent, under });
        (self.items, self.lines, self.runs) = (items, lines, runs);
    }

    /// What a mark does to the runs open.
    fn open(&self, mark: Mark<'_>, runs: &mut Vec<Run>) {
        let run = *runs.last().expect("a text's own run is never closed");
        match mark {
            Mark::Color(color) => runs.push(Run { color: Some(color), ..run }),
            Mark::Size(size) => runs.push(Run { size, ..run }),
            Mark::Style(name) => runs.push(Run { style: self.find(name).unwrap_or(run.style), ..run }),
            Mark::Close if runs.len() > 1 => {
                runs.pop();
            }
            Mark::Close | Mark::Nothing | Mark::Letters(_) | Mark::Icon(_) => {}
        }
    }

    /// A line's reach with a run's added: above the baseline, below, and from the
    /// baseline to where the next line's reach begins, in whole pixels.
    fn reach(&self, reach: Option<(f32, f32, f32)>, run: Run) -> (f32, f32, f32) {
        let known = &self.styles[run.style];
        let whole = |pixels: f32| (pixels * run.size).round();
        let (ascent, descent, under) =
            (whole(known.ascent), whole(known.descent), whole(known.line) - whole(known.ascent));
        match reach {
            None => (ascent, descent, under),
            Some((a, d, u)) => (a.max(ascent), d.max(descent), u.max(under)),
        }
    }

    /// [`Faces::lay`] of `said` in `style` (broken to `wrap`'s width first, with an
    /// ellipsis or not), kept in the place `slot` for [`Faces::emit`] and the frames after:
    /// laid again only when its words, style or width changed, or the glyphs' places
    /// ([`Faces::era`]). The layout depends on nothing else, so a text kept is the one
    /// laying it again would make. Returns whether it was laid now.
    pub(crate) fn lay_kept(
        &mut self,
        slot: usize,
        (style, said, wrap): (usize, &str, Option<(f32, bool)>),
        mut pictures: Pages<'_>,
    ) -> bool {
        if self.kept.len() <= slot {
            self.kept.resize_with(slot + 1, Kept::default);
        }
        let kept = &self.kept[slot];
        if kept.era == self.era && kept.style == Some(style) && kept.wrap == wrap && kept.said == said {
            return false;
        }
        let mut kept = std::mem::take(&mut self.kept[slot]);
        let text = match wrap {
            None => said,
            Some((width, ellipsis)) => {
                let across = |text: &str, from| {
                    let pages = pictures.as_mut().map(|(pictures, stale)| (&mut **pictures, &mut **stale));
                    self.across(style, text, from, pages)
                };
                crate::wrap::flow(said, width, ellipsis, true, across, &mut kept.broken);
                &kept.broken
            }
        };
        self.lay(style, text, 0, pictures);
        kept.items.clone_from(&self.items);
        kept.lines.clone_from(&self.lines);
        said.clone_into(&mut kept.said);
        (kept.era, kept.style, kept.wrap) = (self.era, Some(style), wrap);
        self.kept[slot] = kept;
        true
    }

    /// What the texts' layouts depend on beside their words ([`Faces::era`]).
    pub(crate) fn era(&self) -> u32 {
        self.era
    }

    /// How high the text laid out last is, in pixels of its size.
    fn height(&self) -> f32 {
        height(&self.lines)
    }

    /// How wide the line of `text` that starts at its byte `from` is, in `style`, in
    /// pixels of the text's size: the runs opened before it are open. With `pictures`
    /// its glyphs are drawn too, as a text the renderer measures is about to be drawn,
    /// so that they take their places on the pages in the order they always have.
    pub(crate) fn across(&mut self, style: usize, text: &str, from: usize, pictures: Pages<'_>) -> f32 {
        self.lay(style, text, from, pictures);
        self.lines[0].width
    }

    /// How wide and how high a text is in a style, in pixels of the text's size; with
    /// `pictures`, its glyphs drawn as for [`Faces::across`].
    pub(crate) fn extent(&mut self, style: usize, text: &str, pictures: Pages<'_>) -> (f32, f32) {
        self.lay(style, text, 0, pictures);
        (self.lines.iter().map(|line| line.width).fold(0.0, f32::max), self.height())
    }

    /// One layer of the text kept in `slot` ([`Faces::lay_kept`]): one quad a visible
    /// glyph or an icon, each given to `push`. As for the built-in font, `place.at` is
    /// `align` of the way along each line and the middle of the block's height, and every
    /// glyph stands on whole pixels of the text's size.
    pub(crate) fn emit(&self, slot: usize, place: Place, mut push: impl FnMut(Laid<'_>)) {
        let Some(kept) = self.kept.get(slot).filter(|kept| !kept.lines.is_empty()) else { return };
        let (lines, text) = (&kept.lines, if kept.wrap.is_some() { &kept.broken } else { &kept.said });
        let scale = place.size.max(1) as f32;
        let top = (place.at.1 + height(lines) * scale / 2.0).round();
        let mut baseline = top - lines[0].ascent * scale;
        let mut from = 0;
        for (row, line) in lines.iter().enumerate() {
            if row > 0 {
                baseline -= (lines[row - 1].under + line.ascent) * scale;
            }
            let left = (place.at.0 - place.align * line.width * scale).round();
            for item in &kept.items[from..line.to] {
                let (run, by) = (item.run, scale * item.run.size);
                let color = match place.layer {
                    Layer::Letters => run.color.unwrap_or(place.color),
                    _ => place.color,
                };
                let glyph = match item.shown {
                    Shown::Glyph(glyph) if glyph.part[2] > 0 => glyph,
                    Shown::Glyph(_) => continue,
                    Shown::Icon { name, w, h } => {
                        if place.layer == Layer::Letters {
                            let name = &text[name.0 as usize..name.1 as usize];
                            let x = left + (item.pen.round() + w / 2.0) * scale;
                            let white = Color { a: color.a, ..Color::rgb(0xffffff) };
                            push(Laid::Icon(
                                name,
                                Quad::flat(x, baseline + h * scale / 2.0, w * scale, h * scale, white),
                            ));
                        }
                        continue;
                    }
                };
                // A field's edge is moved and softened in the pixels of its page, and
                // never past what the field holds.
                let known = &self.styles[run.style];
                let fine = known.fine as f32;
                let shape = match known.field {
                    0 if place.layer == Layer::Outline => continue,
                    0 => None,
                    reach => {
                        let reach = known.reach(reach) as f32;
                        let width = (place.edge.0 / by * fine).clamp(0.0, reach - fine);
                        let soft = (place.edge.1 / by * fine).clamp(0.0, 2.0 * (reach - width));
                        Some(Shape::plain(ShapeKind::Field, width, soft, reach, 0.0))
                    }
                };
                let [x, y, w, h] = glyph.part.map(|side| side as f32);
                let page = PAGE as f32;
                // In pixels of the style's size: a field kept finer has `fine` to each.
                let (centre, middle) =
                    ((glyph.left as f32 + w / 2.0) / fine, (glyph.top as f32 + h / 2.0) / fine);
                // The pen stands on whole pixels of the field: of the style's own size for
                // coverage, finer for a style drawn larger, so its kerning is kept.
                let pen = (item.pen * fine).round() / fine;
                push(Laid::Glyph(Quad {
                    image: Some(glyph.page),
                    shape,
                    uv: [x / page, y / page, (x + w) / page, (y + h) / page],
                    ..Quad::flat(
                        left + (pen + centre * run.size) * scale,
                        baseline - middle * by,
                        w * by / fine,
                        h * by / fine,
                        color,
                    )
                }));
            }
            from = line.to;
        }
    }
}

/// How high a text laid out in `lines` is, in pixels of its size.
fn height(lines: &[Line]) -> f32 {
    let (first, last) = (lines[0], lines[lines.len() - 1]);
    let between = lines.windows(2).map(|pair| pair[0].under + pair[1].ascent).sum::<f32>();
    first.ascent + between + last.descent
}

/// How many bytes the mark `text` begins with takes.
fn mark_length(text: &str) -> usize {
    text.find('>').map_or(0, |end| end + 1)
}
