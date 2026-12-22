//! A game's texts: drawn into the batch, and measured as they are drawn.
use super::*;

impl Renderer {
    /// Shares text metrics with scripts without opening a graphics device or rasterising glyphs.
    pub fn text_measure(&self) -> std::rc::Rc<dyn frost_core::TextMeasure> {
        std::rc::Rc::new(Metrics {
            #[cfg(feature = "fonts")]
            faces: self.faces.clone(),
        })
    }
    /// The text of an entity as it is drawn, into `out`: broken where its `Wrap` says,
    /// when it has one. The answer is the row of its `Text` and the style it is in, when
    /// that is one of the game's.
    pub(crate) fn told(
        &mut self,
        world: &World,
        entity: Entity,
        out: &mut String,
    ) -> Option<(usize, Option<usize>)> {
        let row = world.row(entity, self.text)?;
        let text = &world.column_str(self.text, "text")?[row];
        let size = world.column_i32(self.text, "size")?.at(row).max(1) as f32;
        #[cfg(feature = "fonts")]
        let style = self.font.and_then(|font| {
            self.faces.borrow().find(&world.column_str(font, "style")?[world.row(entity, font)?])
        });
        #[cfg(not(feature = "fonts"))]
        let style = None::<usize>;
        let width =
            world.row(entity, self.wrap).and_then(|at| Some(world.column_f32(self.wrap, "w")?.at(at)));
        let ellipsis = world
            .row(entity, self.wrap)
            .is_some_and(|at| world.column_bool(self.wrap, "ellipsis").is_some_and(|values| values.at(at)));
        match width.filter(|width| *width > 0.0) {
            None => text.clone_into(out),
            Some(width) => match style {
                #[cfg(feature = "fonts")]
                Some(style) => {
                    let (faces, pictures, stale) =
                        (&mut *self.faces.borrow_mut(), &mut self.pictures, &mut self.stale);
                    wrap::flow(
                        text,
                        width / size,
                        ellipsis,
                        true,
                        |text, from| faces.across(style, text, from, Some((&mut *pictures, &mut *stale))),
                        out,
                    );
                }
                _ => wrap::flow(
                    text,
                    width / size,
                    ellipsis,
                    false,
                    |text, from| font::across(&text[from..]),
                    out,
                ),
            },
        }
        Some((row, style))
    }

    /// The picture each icon in a text of `world` shows: its own name, or the atlas's of
    /// `ATLAS:FRAME`.
    pub(crate) fn icon_pictures<'a>(&self, world: &'a World) -> Vec<&'a str> {
        #[cfg_attr(not(feature = "fonts"), allow(unused_mut))]
        let mut names = Vec::new();
        #[cfg(feature = "fonts")]
        if let Some(texts) = world.column_str(self.text, "text") {
            let marked = texts.iter().filter(|text| text.contains("<icon="));
            for mark in marked.flat_map(|text| runs::marks(text)) {
                if let runs::Mark::Icon(name) = mark {
                    names.push(name.split_once(':').map_or(name, |(atlas, _)| atlas));
                }
            }
        }
        #[cfg(not(feature = "fonts"))]
        let _ = world;
        names
    }

    /// How wide and how high an entity's `Text` is drawn, in the units of its
    /// `Transform`: what a layout needs to give the text a box. `None` without a `Text`.
    pub fn measure(&mut self, world: &World, entity: Entity) -> Option<(f32, f32)> {
        let mut text = std::mem::take(&mut self.broken);
        let told = self.told(world, entity, &mut text);
        let size = told.and_then(|(row, _)| Some(world.column_i32(self.text, "size")?.at(row).max(1) as f32));
        let extent = told.map(|(_, style)| match style {
            #[cfg(feature = "fonts")]
            Some(style) => {
                self.faces.borrow_mut().extent(style, &text, Some((&mut self.pictures, &mut self.stale)))
            }
            _ => font::extent(&text),
        });
        self.broken = text;
        extent.zip(size).map(|((w, h), size)| (w * size, h * size))
    }
}

struct Metrics {
    #[cfg(feature = "fonts")]
    faces: std::rc::Rc<std::cell::RefCell<faces::Faces>>,
}

impl frost_core::TextMeasure for Metrics {
    fn measure(&self, text: &str, style: &str) -> Option<(f32, f32)> {
        if style.is_empty() {
            return Some(font::extent(text));
        }
        #[cfg(feature = "fonts")]
        {
            let mut faces = self.faces.borrow_mut();
            let style = faces.find(style)?;
            Some(faces.extent(style, text, None))
        }
        #[cfg(not(feature = "fonts"))]
        None
    }
}

/// What a batch's texts are drawn from, borrowed apart from the batch they are pushed to.
pub(crate) struct Texts<'a> {
    pub(crate) world: &'a World,
    /// Every `Transform`'s place, as its parents put it.
    pub(crate) places: (Coords<'a>, Coords<'a>),
    pub(crate) text: ComponentId,
    pub(crate) transform: ComponentId,
    pub(crate) shadow: ComponentId,
    /// The frame rate measured, which a text whose `source` is `"fps"` shows in place of
    /// its own words: the view's, never the world's.
    pub(crate) rate: &'a str,
    /// The error that stopped the game, which a text whose `source` is `"error"` shows on
    /// the game's fatal card (`fatal`).
    pub(crate) error: &'a str,
    /// Whether a text is out of sight, and not laid out: one wholly outside its scroll
    /// view.
    pub(crate) hidden: &'a dyn Fn(Entity) -> bool,
    /// How many pixels of the target a unit of a text's `Transform` is drawn: 0 unknown.
    #[cfg(feature = "fonts")]
    pub(crate) drawn: &'a dyn Fn(Entity) -> f32,
    #[cfg(feature = "fonts")]
    pub(crate) outline: ComponentId,
    #[cfg(feature = "fonts")]
    pub(crate) font: Option<ComponentId>,
    pub(crate) wrap: ComponentId,
    #[cfg(feature = "fonts")]
    pub(crate) faces: &'a std::cell::RefCell<faces::Faces>,
    #[cfg(feature = "fonts")]
    pub(crate) pictures: &'a mut Vec<Picture>,
    #[cfg(feature = "fonts")]
    pub(crate) stale: &'a mut Vec<u32>,
    /// The pictures by name, and atlases' frames, which icons in a text name.
    #[cfg(feature = "fonts")]
    pub(crate) named: &'a HashMap<String, u32>,
    #[cfg(feature = "fonts")]
    pub(crate) frames: &'a frames::Frames,
    pub(crate) broken: &'a mut String,
}

/// Lays out every `Text` of the world and gives each quad to `push`, with the text's
/// layer, its entity and its row in `Transform`: a `Shadow` first, an `Outline`, then
/// the letters.
pub(crate) fn letters(t: Texts<'_>, mut push: impl FnMut(i32, Entity, usize, Quad)) {
    const DECLARED: &str = "Renderer::new declared this field with this type";
    let number = |component, field| t.world.column_f32(component, field).expect(DECLARED);
    let whole = |component, field| t.world.column_i32(component, field).expect(DECLARED);
    let flag = |component, field| t.world.column_bool(component, field).expect(DECLARED);
    let words = |component, field| t.world.column_str(component, field).expect(DECLARED);
    let color = |hex: i32| Color::rgb(hex as u32 & 0x00ff_ffff);
    let (xs, ys) = t.places;
    let (texts, sources) = (words(t.text, "text"), words(t.text, "source"));
    let (sizes, aligns) = (whole(t.text, "size"), number(t.text, "align"));
    let (colors, layers) = (whole(t.text, "color"), whole(t.text, "layer"));
    let (shades, offsets) = (whole(t.shadow, "color"), (number(t.shadow, "x"), number(t.shadow, "y")));
    #[cfg(feature = "fonts")]
    let (blurs, rings) = (number(t.shadow, "blur"), (whole(t.outline, "color"), number(t.outline, "width")));
    #[cfg(feature = "fonts")]
    let styles = t.font.map(|font| (font, words(font, "style")));
    // A text with a `Wrap` is broken to its width first.
    let (wrap, widths) = (t.wrap, number(t.wrap, "w"));
    let ellipses = flag(wrap, "ellipsis");
    let broken = &mut *t.broken;
    // A style kept as fields is kept as fine as the largest of its texts is drawn.
    #[cfg(feature = "fonts")]
    if let Some((font, styles)) = styles {
        let mut faces = t.faces.borrow_mut();
        faces.want_none();
        for (entity, style) in t.world.entities(font).zip(styles) {
            let (Some(row), Some(style)) = (t.world.row(entity, t.text), faces.find(style)) else { continue };
            let pixels = sizes.at(row).max(1) as f32 * (t.drawn)(entity);
            faces.want(style, (pixels - 1.0 / 64.0).ceil().max(1.0) as u32);
        }
        faces.fit_wanted(t.pictures, t.stale);
    }
    // What laying the texts out came to this frame, for the profiler: texts laid out (not
    // those kept from a frame before) and the quads of their letters.
    let (mut laid, mut glyphs) = (0u64, 0u64);
    let mut push = |layer, entity, at, quad| {
        glyphs += 1;
        push(layer, entity, at, quad);
    };
    for (row, entity) in t.world.entities(t.text).enumerate() {
        let Some(at) = t.world.row(entity, t.transform).filter(|_| !(t.hidden)(entity)) else { continue };
        let said = match sources[row].as_str() {
            "fps" => t.rate,
            "error" => t.error,
            _ => &texts[row],
        };
        let width = t.world.row(entity, wrap).map(|at| widths.at(at) / sizes.at(row).max(1) as f32);
        let width = width.filter(|width| *width > 0.0);
        let ellipsis = t.world.row(entity, wrap).is_some_and(|at| ellipses.at(at));
        // In one of the game's styles when the entity has a `Font` that names one.
        #[cfg(feature = "fonts")]
        let styled = styles.and_then(|(font, styles)| Some(&styles[t.world.row(entity, font)?]));
        #[cfg(feature = "fonts")]
        if let Some(style) = styled.and_then(|style| t.faces.borrow().find(style)) {
            // Laid out once, and kept: laid again only when it changed (`Faces::lay_kept`).
            // Then drawn in its layers: the shadow, soft by its `blur`; the outline, the
            // letters' edge moved out; then the letters, and its icons.
            let slot = entity.index() as usize;
            let wrapped = width.map(|width| (width, ellipsis));
            let pages = Some((&mut *t.pictures, &mut *t.stale));
            laid += u64::from(t.faces.borrow_mut().lay_kept(slot, (style, said, wrapped), pages));
            let (faces, pictures) = (&*t.faces.borrow(), &*t.pictures);
            let mut draw = |from: (f32, f32), color: Color, edge: (f32, f32), layer| {
                let place =
                    faces::Place { at: from, align: aligns.at(row), size: sizes.at(row), color, edge, layer };
                faces.emit(slot, place, |laid| match laid {
                    faces::Laid::Glyph(quad) => push(layers.at(row), entity, at, quad),
                    faces::Laid::Icon(name, quad) => {
                        let found = (t.named, t.frames, &pictures[..]);
                        icon(name, quad, found, |quad| push(layers.at(row), entity, at, quad));
                    }
                });
            };
            if let Some(cast) = t.world.row(entity, t.shadow) {
                let from = (xs.at(at) + offsets.0.at(cast), ys.at(at) + offsets.1.at(cast));
                draw(from, color(shades.at(cast)), (0.0, blurs.at(cast)), faces::Layer::Shadow);
            }
            if let Some(ring) = t.world.row(entity, t.outline) {
                draw(
                    (xs.at(at), ys.at(at)),
                    color(rings.0.at(ring)),
                    (rings.1.at(ring), 0.0),
                    faces::Layer::Outline,
                );
            }
            draw((xs.at(at), ys.at(at)), color(colors.at(row)), (0.0, 0.0), faces::Layer::Letters);
            continue;
        }
        laid += 1;
        let text = match width {
            None => said,
            Some(width) => {
                wrap::flow(
                    said,
                    width,
                    ellipsis,
                    false,
                    |text, from| font::across(&text[from..]),
                    &mut *broken,
                );
                &*broken
            }
        };
        // A shadow is the same text drawn first, so under, moved and in one colour.
        if let Some(cast) = t.world.row(entity, t.shadow) {
            let style = font::Style {
                at: (xs.at(at) + offsets.0.at(cast), ys.at(at) + offsets.1.at(cast)),
                align: aligns.at(row),
                size: sizes.at(row),
                color: color(shades.at(cast)),
                image: FONT,
            };
            font::layout(text, style, |quad| push(layers.at(row), entity, at, quad));
        }
        let style = font::Style {
            at: (xs.at(at), ys.at(at)),
            align: aligns.at(row),
            size: sizes.at(row),
            color: color(colors.at(row)),
            image: FONT,
        };
        font::layout(text, style, |quad| push(layers.at(row), entity, at, quad));
    }
    frost_profile::work("text_laid", laid);
    frost_profile::work("glyph_quads", glyphs);
}

/// Draws the icon `name` (a picture, or `ATLAS:FRAME` an atlas's frame) where `quad` is,
/// with its colour, giving each quad to `push`: a frame trimmed or turned on its page is
/// drawn as a sprite showing it is. An icon of nothing handed over draws nothing.
#[cfg(feature = "fonts")]
fn icon(
    name: &str,
    quad: Quad,
    (named, frames, pictures): (&HashMap<String, u32>, &frames::Frames, &[Picture]),
    mut push: impl FnMut(Quad),
) {
    let Some((atlas, frame)) = name.split_once(':') else {
        let Some(&image) = named.get(name) else { return };
        let picture = &pictures[image as usize];
        let (across, down) = picture.spread();
        let uv = [0.0, 0.0, picture.width as f32 / across as f32, picture.height as f32 / down as f32];
        return push(Quad { image: Some(image), uv, ..quad });
    };
    // Its middle on the line, whatever pivot it has as a sprite.
    let Some(framed) = frames.frame(atlas, frame).map(|framed| Framed { pivot: None, ..framed }) else {
        return;
    };
    let Some(&image) = named.get(frames::page_name(atlas, framed.page).as_str()) else { return };
    let picture = &pictures[image as usize];
    let asked =
        frames::Asked { src: [0; 4], size: (quad.w, quad.h), borders: [0.0; 4], flip: (false, false) };
    let spread = picture.spread();
    frames::pieces(&framed, (spread.0 as f32, spread.1 as f32), asked, |piece| {
        let (x, y) = (quad.x + piece.offset.0, quad.y + piece.offset.1);
        let (w, h, rotation) = match piece.turned {
            false => (piece.size.0, piece.size.1, 0.0),
            true => (piece.size.1, piece.size.0, std::f32::consts::FRAC_PI_2),
        };
        push(Quad { image: Some(image), uv: piece.uv, x, y, w, h, rotation, ..quad });
    });
}

/// The text styles a game is given, and what they cost to keep.
impl Renderer {
    /// Gives the game a text style: a name a `Font` component asks for, what it is made
    /// of (a size in pixels to the em, 4 to 200, and whether its glyphs are distance
    /// fields), and one to eight TrueType or OpenType font files.
    /// Each character is drawn from the first of them that has it. A name that is
    /// already known gets the new fonts, which is how a changed file is shown.
    ///
    /// The files must be the game's own: the library that reads them (stb_truetype)
    /// trusts what a font file says about itself and must never be given a file from a player or the network.
    #[cfg(feature = "fonts")]
    pub fn set_font(&mut self, style: &str, made: TextStyle, files: Vec<Vec<u8>>) -> Result<(), FontError> {
        self.faces.borrow_mut().set(style, made, files, &mut self.pictures, &mut self.stale)
    }

    /// Gives back what the renderer can make again, for a system short of memory: the
    /// glyphs drawn so far and every glyph page but the first (the faces' `forget`).
    /// The next picture draws what it shows afresh. The answer is the bytes given back.
    pub fn let_go(&mut self) -> usize {
        #[cfg(feature = "fonts")]
        return self.faces.borrow_mut().forget(&mut self.pictures, &mut self.stale, true);
        #[cfg(not(feature = "fonts"))]
        0
    }

    /// The first `Font` of `world` whose `style` is not one the renderer was given: its
    /// entity and that name. An empty style is the built-in font and is never reported.
    pub fn missing_font<'a>(&self, world: &'a World) -> Option<(Entity, &'a str)> {
        let font = self.font?;
        let styles = world.column_str(font, "style").expect("Renderer::with declared this field");
        let mut asked = world.entities(font).zip(styles).filter(|(_, style)| !style.is_empty());
        asked.find(|(_, style)| !self.has_style(style)).map(|(entity, style)| (entity, style.as_str()))
    }

    fn has_style(&self, style: &str) -> bool {
        #[cfg(feature = "fonts")]
        return self.faces.borrow().find(style).is_some();
        #[cfg(not(feature = "fonts"))]
        {
            let _ = style;
            false
        }
    }
}
