//! `frost_render` is layer 3 of Coldwave: it draws a world.
//!
//! It draws four things: flat rectangles, sprites (a picture, or a part of one), text
//! in the engine's built-in font, and tilemaps (a grid of tiles from one picture). An
//! entity is drawn when it has a `Transform` and one or more of `Rect`, `Sprite`, `Text`
//! and `Tilemap`. A `Camera` chooses the part of the world that is seen, `Screen`
//! keeps an entity where it is on the frame whatever the camera does, `Rotation` turns
//! its rectangle and sprite, and `Opacity`
//! makes what an entity draws see-through, or hides it.
//! [`Renderer::new`] declares the eight components, and this is their reference.
//!
#![doc = include_str!("../reference.md")]
//!
//! # The renderer
//!
//! The text above is [`REFERENCE`], written for a game's author. For a host: the caller
//! chooses the view; the renderer reads no files and is handed each picture's decoded
//! pixels under its name ([`Renderer::set_image`]); pictures are sampled the way
//! [`Renderer::set_filter`] says, [`Filter::Nearest`] or [`Filter::Linear`].

mod atmosphere;
#[cfg(feature = "baked")]
pub mod bake;
mod boxes;
mod built;
mod casting;
mod changes;
mod clip;
mod controls;
mod declare;
mod drawn;
#[cfg(feature = "fonts")]
mod faces;
#[cfg(feature = "fonts")]
mod field;
mod fit;
mod fog;
mod font;
#[cfg(feature = "fonts")]
mod font_error;
mod frames;
mod grounds;
mod hit;
mod interface;
mod kept;
mod known;
mod lamps;
mod lineage;
mod lods;
#[cfg(feature = "masks")]
mod masked;
mod meshes;
mod notice;
#[cfg(feature = "order")]
mod order;
mod passes;
#[cfg(feature = "terrain")]
mod picked;
mod pictures;
mod placed;
mod posed;
mod rendering;
#[cfg(feature = "fonts")]
mod runs;
mod seeing;
mod shown;
mod sky;
mod slice;
mod slow;
mod solids;
#[cfg(feature = "specks")]
mod specks;
mod splash;
#[cfg(feature = "terrain")]
mod terrain;
mod text;
mod tilemap;
mod tinted;
#[cfg(feature = "fonts")]
mod ttf;
mod wrap;

use pictures::Picture;

use std::collections::HashMap;

pub use frames::{page_name, Framed};
use frost_core::{ComponentId, Entity, World};
use frost_gfx::{
    Batch, Camera, Color, Gfx, GfxError, Image, Mesh, MeshDraw, Presented, Quad, Surface, Target,
};
pub use frost_gfx::{Filter, MeshData};
pub use hit::{Drawn, Hit};
pub use known::ModelsKnown;
pub use meshes::{Eye, GroundLayer, Look, Parts};
pub use shown::Shown;
pub use solids::{Solid, Solids};
#[cfg(feature = "specks")]
pub use specks::{Flipbook, Leaf};
pub use splash::{Splash, SPLASH_IN};
#[cfg(feature = "terrain")]
pub use terrain::{Match, Missing, Terrain, TerrainError, MOST_TERRAINS};
#[cfg(feature = "fonts")]
pub use {faces::TextStyle, font_error::FontError};

/// The components that are drawn, as a game's author reads them, in Markdown: every field
/// with its type, default and meaning, and the rules of drawing. This crate's
/// documentation includes it and `frost reference` prints it; a test checks its table
/// against the components [`Renderer::new`] declares.
pub const REFERENCE: &str = include_str!("../reference.md");

/// The component an entity's inherited opacity and scale are read from, when a game has
/// it: `alpha`, `x` and `y`, each multiplying the entity's own.
const INHERIT: &str = "Inherit";

/// The font's place among the pictures of a draw. Named pictures follow it.
const FONT: u32 = 0;

pub use controls::{Control, ControlKind, ControlsLook};

/// Draws a world. Make one per world and keep it: it holds the batch between frames, so
/// drawing does not allocate once the batch has reached its size.
#[derive(Debug)]
pub struct Renderer {
    transform: ComponentId,
    rect: ComponentId,
    sprite: ComponentId,
    text: ComponentId,
    tilemap: ComponentId,
    camera: ComponentId,
    screen: ComponentId,
    opacity: ComponentId,
    /// `Tint`: multiplies the colours of what a thing and everything under it draws.
    tint: ComponentId,
    rotation: Option<ComponentId>,
    shadow: ComponentId,
    /// `Outline`: a text's, when its style is kept as distance fields.
    #[cfg(feature = "fonts")]
    outline: ComponentId,
    pivot: ComponentId,
    blend: ComponentId,
    slice: ComponentId,
    y_sort: ComponentId,
    /// `Order`: a thing's place within its layer, and whether it gathers its parts.
    #[cfg(feature = "order")]
    ordered: ComponentId,
    /// The things drawn, ranked by `Order` and groups (`order.rs`) in a frame that has one.
    #[cfg(feature = "order")]
    ranks: order::Ranks,
    /// `Mask`, and the last batch's masks (`masked.rs`).
    #[cfg(feature = "order")]
    mask: ComponentId,
    #[cfg(feature = "masks")]
    masked: masked::Masked,
    /// 2D lights (`lights2d.rs`): `Light` when a scene gives one, and the picture's lights.
    #[cfg(feature = "lights2d")]
    lit: lights2d::Lit,
    scale: Option<ComponentId>,
    shape: ComponentId,
    /// `Corners`, `Border`, `Halo` and `Gradient`: how a box looks (`boxes.rs`).
    boxes: boxes::Ids,
    repeat: ComponentId,
    /// `Font`, in a world that was given it.
    font: Option<ComponentId>,
    wrap: ComponentId,
    /// A text as its `Wrap` breaks it. Kept between texts.
    broken: String,
    /// Design height for screen-space drawing; zero keeps pixel units.
    ui_fit: u32,
    /// The game's text styles and the glyphs drawn so far.
    #[cfg(feature = "fonts")]
    faces: std::rc::Rc<std::cell::RefCell<faces::Faces>>,
    /// Pictures whose pixels changed since they were put on the device.
    stale: Vec<u32>,
    /// Pictures that let their pixels go for a system short of memory, the device's copy
    /// kept ([`Renderer::let_go_of_pictures`]): each is read again from its file when the
    /// device is new ([`Renderer::gone`]).
    gone: Vec<u32>,
    /// Each quad with its layer, depth, entity slot and the order it was made in, in that
    /// order: sorted by the first four, it is the order things are drawn in (`order`).
    /// Last, its clip: 0 for none, else one more than its place in `clip_rects`.
    sorted: Vec<(i32, f32, u32, u32, Quad, u32)>,
    /// The order `sorted` is drawn in: the places in it, in the order drawn.
    order: drawn::Order,
    /// The picture each sprite row names, by its place in `pictures`: worked out again
    /// only when the names (or the rows) or the named pictures change. With the version
    /// of `Sprite.image` and how many pictures are named, when it was.
    images_of: ((u64, usize), Vec<Option<u32>>),
    /// Atlases' frames, and the one each sprite row shows.
    frames: frames::Frames,
    /// Of the last batch, the quads (by the order made) drawn a quarter turn more than
    /// their sprite, for a frame that lies turned on its page; in the order made.
    quarters: Vec<u32>,
    /// The first of the batch's quads, in the order they were made, that is a tile.
    tiles_from: u32,
    quads: Vec<Quad>,
    notice: Option<notice::Notice>,
    /// Where each layer's quads begin in `quads`: the layer, and its first quad.
    layers: Vec<(i32, u32)>,
    /// The runs of `quads` drawn inside a scroll view's rectangle ([`Batch::clips`]),
    /// and the rectangles the batch's quads were clipped to, in frame units.
    clips: Vec<(u32, u32, [f32; 4], f32)>,
    clip_rects: Vec<([f32; 4], f32)>,
    /// In a 3D game: its `Camera`, `Mesh` and `Light`; the meshes handed over by name, in
    /// the order they came; those on the device; and a frame's placed meshes.
    solid: Option<meshes::Components>,
    // Boxed: a kilobyte of the sky's settings and its slices in progress would otherwise
    // ride in every frame that moves a renderer, and a 2D player's web build has 64 kB
    // of stack (measured: the physics template's WebGL2 page ran out of it).
    atmosphere: Box<atmosphere::Cache>,
    /// `Pass`, and the frame graph's passes by name, which it names.
    pass: ComponentId,
    pass_names: Vec<String>,
    meshes: Vec<(String, meshes::Parts)>,
    /// The grounds, by name, cut into tiles.
    grounds: Vec<(String, grounds::Tiled)>,
    /// How many pixels high the target drawn into last is: what a ground's tiles' levels are picked for.
    target_tall: u32,
    /// The strongest blur a box of glass asked in the last batch, in pixels of the target:
    /// how far down the backdrop's blur reaches (`boxes::glass_strengths`).
    glass_blur: f32,
    /// How many pixels of the target the frame drawn into now has to a unit, as large as
    /// it fits: what a style kept as fields is kept as fine as (`faces::Faces::fit`).
    pixels: f32,
    on_device: Vec<Mesh>,
    /// The world's meshes held as models (`built.rs`).
    held: built::Held,
    /// The things drawn bent by joints, the frame's joints and poses' shapes (`posed.rs`).
    posing: posed::Posing,
    lods: lods::Lods,
    /// Of each of `draws`, its order key and its thing's slot.
    placed: Vec<(u32, u32)>,
    /// Each model's parts' colours under each `Tints.list` met (`tinted.rs`).
    tinted: tinted::Tinted,
    casting: casting::Casting,
    /// The last batch's composed places (`placed.rs`), which its meshes are drawn from.
    places: placed::Cache,
    inherited: lineage::Cached,
    /// The world to clip space the last picture's meshes were drawn with: None in 2D.
    drawn_clip: Option<[f32; 16]>,
    /// The eye looked from in place of the world's camera ([`Renderer::look_from`]), and
    /// what `drawn_clip` was before it.
    looking: Option<(Eye, Option<[f32; 16]>)>,
    /// What the last batch was built from and the quads it made ([`Renderer::batch_seeing`]):
    /// a frame whose inputs are the same keeps them and builds nothing.
    built: (Option<kept::Inputs>, Vec<Quad>),
    /// Pixel-perfect (`[window] pixel`, [`Renderer::set_pixel`]).
    #[cfg(feature = "pixel")]
    pixel: bool,
    /// A target of another shape is filled ([`Renderer::fill_target`]): the world goes on beside
    /// the frame, with no bars.
    filling: bool,
    draws: Vec<MeshDraw>,
    /// The frame's view model, drawn apart (`viewmodel.rs`).
    view_model: viewmodel::Kept,
    /// How many of the last of `draws` are specks (`frost_core::specks`).
    specks: u32,
    /// The graph's materials, by name, in its order.
    materials: Vec<String>,
    /// Each material's own pictures, by name (`MaterialSpec::pictures`).
    material_pictures: Vec<Vec<String>>,
    /// The font, then every picture handed over, in the order they came.
    pictures: Vec<Picture>,
    /// Where each named picture is in `pictures`.
    named: HashMap<String, u32>,
    /// What specks may show: the clips they play and the speck models painted with pictures.
    #[cfg(feature = "specks")]
    looks: specks::Looks,
    /// How named pictures are sampled.
    filter: Filter,
    /// The pictures on the graphics device, in the order of `pictures`. Empty until the
    /// first draw, and again whenever a picture or the device changed.
    uploaded: Vec<Image>,
    /// The pictures a second a `Text` whose `source` is `"fps"` shows where none is measured.
    rate: u32,
    /// The seconds of the step drawn (`set_clock`).
    clock: f32,
    /// What a `Text` whose `source` is `"error"` shows: the error that stopped the game.
    error: String,
    /// Where the lines of every tilemap's rows are.
    lines: tilemap::Lines,
    /// The terrain sets, each by the path of the picture it is drawn on ([`Renderer::set_terrains`]).
    #[cfg(feature = "terrain")]
    terrains: Vec<(String, terrain::Terrain)>,
    /// Each terrain map's tiles, picked when its text changes.
    #[cfg(feature = "terrain")]
    picked: picked::Kept,
}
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

    /// The pictures a second a `Text` whose `source` is `"fps"` shows in a picture taken
    /// off-screen, or before a window has shown a second of them ([`Shown::rate`]): the
    /// game's own, so that a shot is the same on every machine. 60 until set.
    pub fn set_rate(&mut self, rate: u32) {
        self.rate = rate;
    }

    /// The seconds of the step the world is at (its steps times the length of one), which
    /// a material's functions read as `clock()`. 0 until set.
    pub fn set_clock(&mut self, seconds: f32) {
        self.clock = seconds;
    }

    /// The line a `Text` whose `source` is `"error"` shows: the error that stopped the
    /// game, which a shipped player's fatal card says (`fatal`). Empty until set.
    pub fn set_error(&mut self, line: &str) {
        line.clone_into(&mut self.error);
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

    /// Clears a window to `clear`, draws `world` as seen by `camera`, and hands the frame
    /// to the display. The same batch as [`Renderer::render`], into a window: one that is
    /// not the frame's shape has bars of `clear`, and the frame is never stretched. `safe`
    /// is how far in from the window's left, top, right and bottom the frame may go (a
    /// phone's notch and home bar): the frame is fitted inside that, the bars run under it.
    /// `overlay` is drawn over the game, in the frame's units: a player's touch controls,
    /// which are no part of the world. Both are [`Shown`].
    pub fn present(
        &mut self,
        world: &World,
        gfx: &mut Gfx,
        surface: &mut Surface,
        clear: Color,
        camera: Camera,
        shown: Shown<'_>,
    ) -> Result<Presented, GfxError> {
        let _frame = frost_profile::span("render.frame");
        let prepare = frost_profile::span("render.prepare");
        let atlas = (!shown.controls.is_empty()).then(|| self.controls_atlas()).transpose()?;
        let size = (surface.width(), surface.height());
        let splash = self.splash_ready(size, shown)?;
        let asked = self.rate;
        self.rate = shown.rate.unwrap_or(asked);
        let pixel = self.pixel();
        self.pixels = fit::pixels(camera, size, pixel);
        self.batch(world, camera);
        self.rate = asked;
        self.upload(gfx)?;
        self.upload_meshes(world, gfx)?;
        let over = self.quads.len() as u32;
        let fitted = fit::fit_within(
            camera,
            size,
            if shown.under { [0; 4] } else { shown.safe },
            clear,
            &mut self.quads,
            pixel,
        );
        font::on_whole_pixels(&mut self.quads[..over as usize], FONT, fitted, size);
        if let Some(atlas) = atlas {
            self.draw_controls(world, camera, fitted, size, shown, atlas);
        }
        if let Some((splash, layout, picture)) = splash {
            self.draw_splash(fitted, size, &layout, splash, picture);
        }
        if shown.running_slow {
            slow::draw(&mut self.quads, fitted, size, shown.safe, shown.scale);
        }
        #[cfg(feature = "timings")]
        timings::draw(&mut self.quads, fitted, size, shown.safe, shown.scale, shown.timings);
        self.draw_notice(fitted, size);
        self.target_tall = surface.height();
        drop(prepare);
        let view = self.solid(world, camera, fitted);
        self.hulls(gfx);
        let _finish = frost_profile::span("render.finish");
        self.drawn_clip = self.solid.is_some().then_some(view.clip);
        let (quads, layers, meshes) = (&self.quads, &self.layers, &self.draws);
        let (tuned, joints) = (&self.tuned(world), &self.posing.joints);
        let specks = self.specks;
        let batch = Batch {
            clear,
            camera: fitted,
            quads,
            layers,
            clips: &self.clips,
            #[cfg(feature = "masks")]
            masks: self.masks(),
            #[cfg(feature = "lights2d")]
            lights: self.lit.lights(),
            over,
            meshes,
            specks,
            tuned,
            view,
            joints,
            atlas_casts: &[],
            instance_ids: &self.casting.ids,
            visibility: &self.casting.visibility,
            bounds: &self.casting.bounds.packed,
            held: &self.view_model.draws,
        };
        gfx.present(surface, &batch, &self.uploaded, &self.on_device)
    }
    /// Fills `self.quads` from the world, in the frame `view`'s units: by layer, then slot, so one world, one batch.
    fn batch(&mut self, world: &World, view: Camera) {
        self.batch_seeing(world, view, None);
    }
    /// Builds the batch: [`Renderer::batch_seeing`] of a frame whose inputs changed.
    pub(crate) fn build(&mut self, world: &World, view: Camera, seen: Option<[f32; 4]>) {
        self.take_meshes(world);
        const DECLARED: &str = "Renderer::new declared this field with this type";
        let number = |component, field| world.column_f32(component, field).expect(DECLARED);
        let whole = |component, field| world.column_i32(component, field).expect(DECLARED);
        let flag = |component, field| world.column_bool(component, field).expect(DECLARED);
        let words = |component, field| world.column_str(component, field).expect(DECLARED);
        // A thing under a parent with a `Transform` is drawn where the parents put it.
        self.places.keep(world, self.transform);
        let placed = self.places.as_ref();
        let (xs, ys) = match &placed {
            Some(placed) => (&placed.xs[..], &placed.ys[..]),
            None => (number(self.transform, "x"), number(self.transform, "y")),
        };
        // Its turn and scale too, in 2D: a 3D game's picture is drawn unturned, as ever.
        let flat = self.rotation.is_some();
        let composed =
            |entity: Entity| placed.as_ref().filter(|_| flat).and_then(|placed| placed.turn(entity));
        // An entity's row in a component no entity has is not looked for: most of the
        // components below are on few things or none, and each look is a check that the
        // entity lives and a step into the component's rows.
        let row_of = |entity: Entity, component: ComponentId| match world.len(component) {
            0 => None,
            _ => world.row(entity, component),
        };
        let mapped = world.version(self.tilemap, "rows").expect(DECLARED);
        self.lines.keep(mapped, words(self.tilemap, "rows"));
        let color = |hex: i32| Color::rgb(hex as u32 & 0x00ff_ffff);
        let (middle, eye, zoom) = self.eye(world, view);
        // Pixel-perfect: the camera on whole frame units, and each quad of the world.
        let pixel = self.pixel() && self.solid.is_none();
        let eye = if pixel { fit::eye(eye, middle, zoom) } else { eye };
        let screen = self.screen;
        let (opacity, alphas) = (self.opacity, number(self.opacity, "alpha"));
        // What a thing takes from the things it is under: their Opacity and Tint.
        let (tint, tints_of) = (self.tint, whole(self.tint, "color"));
        self.inherited.keep(world, self.opacity, self.tint);
        let lineage = self.inherited.as_ref();
        // In a 3D game there is no 2D `Rotation` or `Scale` (`Renderer::in_space`).
        let (rotation, angles) = (self.rotation, self.rotation.map_or(&[][..], |c| number(c, "angle")));
        let (pivot, pivots) = (self.pivot, (number(self.pivot, "x"), number(self.pivot, "y")));
        #[cfg(feature = "lights2d")]
        self.lit.at(world, (xs, ys), &composed, (eye, middle, zoom, view));
        // A rectangle or a sprite turned, anticlockwise in degrees, about its centre or about its
        // pivot: the point of it, counted from its centre, that stands on `Transform`. `offset` is
        // where the quad's own centre is from the entity's: a piece of a sliced sprite is not at its middle.
        let scales = self.scale.map_or((&[][..], &[][..]), |c| (number(c, "x"), number(c, "y")));
        let scale = self.scale;
        // How many times larger an entity is drawn, across and up, about the point that
        // stands on `Transform`. Below 0 mirrors it.
        // What an entity takes from what it is in multiplies its own: `Inherit` is the
        // interface's component, there in a game that has one and found by its name.
        let columns = world.component(INHERIT).and_then(|inherit| {
            let of = |field| world.column_f32(inherit, field);
            Some((inherit, of("alpha")?, of("x")?, of("y")?, of("turn")))
        });
        // The rectangle the scroll views a node is in leave it (`clip.rs`).
        let clips = clip::Columns::of(world);
        let clip_rects = &mut self.clip_rects;
        clip_rects.clear();
        let taken = |entity: Entity| {
            let (inherit, alphas, xs, ys, _) = columns?;
            row_of(entity, inherit).map(|at| (alphas[at], xs[at], ys[at]))
        };
        // How far the interface turns a node, with all it draws, about `Transform`: in
        // radians, 0 for anything else and for an `Inherit` declared without a turn.
        let spun = |entity: Entity| {
            let turn = columns.and_then(|(inherit, .., turns)| Some(turns?[row_of(entity, inherit)?]));
            turn.map_or(0.0, f32::to_radians)
        };
        let grown = |entity: Entity| {
            let own = match composed(entity) {
                Some((_, x, y)) => (x, y),
                None => scale
                    .and_then(|c| row_of(entity, c))
                    .map_or((1.0, 1.0), |at| (scales.0[at], scales.1[at])),
            };
            taken(entity).map_or(own, |(_, x, y)| (own.0 * x, own.1 * y))
        };
        let turned = |entity: Entity, quad: Quad, offset: (f32, f32)| {
            let rotation = match composed(entity) {
                Some((angle, _, _)) => angle.to_radians(),
                None => rotation.and_then(|c| row_of(entity, c)).map_or(0.0, |at| angles[at].to_radians()),
            };
            let rotation = rotation + spun(entity);
            let held = row_of(entity, pivot).map_or((0.0, 0.0), |at| (pivots.0[at], pivots.1[at]));
            let by = grown(entity);
            let quad = Quad { w: quad.w * by.0, h: quad.h * by.1, ..quad };
            let (x, y) = ((offset.0 - held.0) * by.0, (offset.1 - held.1) * by.1);
            if (x, y) == (0.0, 0.0) {
                return Quad { rotation, ..quad };
            }
            let (sin, cos) = rotation.sin_cos();
            Quad { x: quad.x + (x * cos - y * sin), y: quad.y + (x * sin + y * cos), rotation, ..quad }
        };
        let (blend, adds) = (self.blend, number(self.blend, "add"));
        let (y_sort, transform, feet) = (self.y_sort, self.transform, number(self.y_sort, "foot"));
        // Within a layer, entities that sort by height come after those that do not, the
        // higher first, so the lower one is in front.
        let depth_of = |entity: Entity| {
            row_of(entity, y_sort).map_or(f32::NEG_INFINITY, |at| {
                world.row(entity, transform).map_or(0.0, |row| -(ys[row] + feet[at]))
            })
        };
        let sorted = &mut self.sorted;
        sorted.clear();
        #[cfg(feature = "order")]
        let (mask, masking) = (self.mask, cfg!(feature = "masks") && world.len(self.mask) > 0);
        #[cfg(feature = "masks")]
        let masked = self.masked.cleared();
        let count = std::cell::Cell::new(0);
        let ui_scale = if self.ui_fit == 0 { 1.0 } else { (view.top - view.bottom) / self.ui_fit as f32 };
        // An entity's opacity scales the alpha of all it draws; none left, none drawn.
        let alpha_of = |entity: Entity| {
            let alpha = row_of(entity, opacity).map_or(1.0, |at| alphas[at].min(1.0));
            let alpha = taken(entity).map_or(alpha, |(inherited, _, _)| alpha * inherited);
            let above = lineage.as_ref().and_then(|lineage| lineage.of_entity(entity));
            (above.map_or(alpha, |(above, _)| alpha * above), above)
        };
        // Quads made and then left out for no alpha: work a frame should not do.
        let left_out = std::cell::Cell::new(0u64);
        let mut push = |layer: i32, entity: Entity, quad: Quad| {
            let (alpha, above) = alpha_of(entity);
            if alpha <= 0.0 {
                left_out.set(left_out.get() + 1);
                return;
            }
            #[cfg(feature = "shadows2d")]
            self.lit.shadows.take(world, (entity, &quad), &row_of);
            let a = (f32::from(quad.color.a) * alpha.min(1.0)).round() as u8;
            let add = row_of(entity, blend).map_or(quad.add, |at| adds[at].clamp(0.0, 1.0));
            // Its own Tint and those of the things above it multiply its colours.
            let mut by = above.map_or([1.0; 3], |(_, tinted)| tinted);
            if let Some(at) = row_of(entity, tint) {
                let rgb = tints_of[at] as u32;
                for (c, shift) in [16, 8, 0].into_iter().enumerate() {
                    by[c] *= f32::from(((rgb >> shift) & 0xff) as u8) / 255.0;
                }
            }
            let times = |channel: u8, by: f32| (f32::from(channel) * by).round() as u8;
            let color = Color {
                r: times(quad.color.r, by[0]),
                g: times(quad.color.g, by[1]),
                b: times(quad.color.b, by[2]),
                a,
            };
            let mut quad = Quad { color, add, ..quad };
            if let Some(shape) = &mut quad.shape {
                boxes::dim(shape, alpha, by);
            }
            let on_screen = row_of(entity, screen).is_some();
            let framed = |x: f32, y: f32| match on_screen {
                true => (x * ui_scale, y * ui_scale),
                false => ((x - eye.0) * zoom + middle.0, (y - eye.1) * zoom + middle.1),
            };
            let quad = match on_screen {
                true => interface::scale(quad, ui_scale),
                false => {
                    let (x, y) = framed(quad.x, quad.y);
                    let quad = Quad { x, y, w: quad.w * zoom, h: quad.h * zoom, ..quad };
                    if pixel {
                        fit::snapped(quad)
                    } else {
                        quad
                    }
                }
            };
            // A quad wholly outside its clip is not drawn at all; one partly in it is
            // drawn inside its rectangle.
            let clip = match clips.as_ref().and_then(|clips| Some((clips.rect(entity, &row_of)?, clips))) {
                None => 0,
                Some(([left, bottom, right, top], clips)) => {
                    let ((left, bottom), (right, top)) = (framed(left, bottom), framed(right, top));
                    let rect = [left.min(right), bottom.min(top), left.max(right), bottom.max(top)];
                    if !clip::meets(&quad, rect) {
                        return;
                    }
                    let radius = clips.radius(entity, &row_of) * if on_screen { ui_scale } else { zoom };
                    if clip_rects.last() != Some(&(rect, radius)) {
                        clip_rects.push((rect, radius));
                    }
                    clip_rects.len() as u32
                }
            };
            let made = count.replace(count.get() + 1);
            #[cfg(feature = "masks")]
            if masking && row_of(entity, mask).is_some() {
                masked.take(entity.index(), made, quad);
                return;
            }
            sorted.push((layer, depth_of(entity), entity.index(), made, quad, clip));
        };

        // A box with `Corners`, `Border`, `Halo` or `Gradient` is drawn by `boxes.rs`, its
        // lengths grown with the entity and the camera's zoom as a Shape's stroke is.
        let looks = boxes::Columns::of(world, self.boxes);
        // The strongest blur a box of glass asks this frame, in frame units.
        let blurred = std::cell::Cell::new(0.0f32);
        let looked = |entity: Entity| {
            let by = grown(entity);
            let look = looks.look(entity, &row_of)?;
            let on_screen = row_of(entity, screen).is_some();
            let by = by.0.abs().min(by.1.abs()) * if on_screen { 1.0 } else { zoom };
            if let Some((blur, _)) = look.glass {
                blurred.set(blurred.get().max(blur * by * if on_screen { ui_scale } else { 1.0 }));
            }
            Some((look, by))
        };
        let (ws, hs) = (number(self.rect, "w"), number(self.rect, "h"));
        let (colors, layers) = (whole(self.rect, "color"), whole(self.rect, "layer"));
        let fills = number(self.rect, "alpha");
        // A thing at no alpha has every quad left out (`push`): none is made. Its look is
        // still asked, since the strongest blur any glass asks is the backdrop's.
        let unseen = |entity: Entity| alpha_of(entity).0 <= 0.0;
        for (row, entity) in world.entities(self.rect).enumerate() {
            let Some(at) = world.row(entity, self.transform) else { continue };
            if unseen(entity) {
                looked(entity);
                continue;
            }
            // The fill's own alpha, its byte rounded once; 1 is the colour as it always was.
            let a = (fills[row].clamp(0.0, 1.0) * 255.0).round() as u8;
            let fill = Color { a, ..color(colors[row]) };
            let quad = turned(entity, Quad::flat(xs[at], ys[at], ws[row], hs[row], fill), (0.0, 0.0));
            match looked(entity) {
                Some((look, by)) => look.emit(quad, by, |quad| push(layers[row], entity, quad)),
                None => push(layers[row], entity, quad),
            }
        }

        // The specks of the bursts emitters let go, in 2D (`specks.rs`); a 3D game draws them
        // with its meshes.
        #[cfg(feature = "specks")]
        if self.solid.is_none() {
            let (named, pictures, frames, flipbooks) =
                (&self.named, &self.pictures, &self.frames, &self.looks.flipbooks);
            specks::flat(world, specks::Known { named, pictures, frames, flipbooks }, &mut push);
        }

        // Shapes: a ring, a disc or a line in a rectangle drawn as a Rect is. Its stroke and
        // dashes grow with the entity, and with the camera's zoom as the rectangle does.
        let (ws, hs) = (number(self.shape, "w"), number(self.shape, "h"));
        let (colors, layers) = (whole(self.shape, "color"), whole(self.shape, "layer"));
        let (kinds, widths, dashes) =
            (words(self.shape, "kind"), number(self.shape, "width"), number(self.shape, "dash"));
        let (froms, tos) = (number(self.shape, "from"), number(self.shape, "to"));
        for (row, entity) in world.entities(self.shape).enumerate() {
            let Some(at) = world.row(entity, self.transform).filter(|_| !unseen(entity)) else { continue };
            let kind = match kinds[row].as_str() {
                "disc" => frost_gfx::ShapeKind::Disc,
                "line" => frost_gfx::ShapeKind::Line,
                _ => frost_gfx::ShapeKind::Ring,
            };
            let by = grown(entity);
            let thick =
                by.0.abs().min(by.1.abs()) * if row_of(entity, screen).is_some() { 1.0 } else { zoom };
            let shape = frost_gfx::Shape::plain(
                kind,
                widths[row].max(0.0) * thick,
                froms[row].to_radians(),
                tos[row].to_radians(),
                dashes[row].max(0.0) * thick,
            );
            let quad = Quad {
                shape: Some(shape),
                ..Quad::flat(xs[at], ys[at], ws[row], hs[row], color(colors[row]))
            };
            push(layers[row], entity, turned(entity, quad, (0.0, 0.0)));
        }

        let names = words(self.sprite, "image");
        // Which picture each row names: a lookup by name each, only when a name, the
        // rows or the named pictures changed since the last frame.
        let stamp = (world.version(self.sprite, "image").expect(DECLARED), self.named.len());
        if self.images_of.0 != stamp || self.images_of.1.len() != names.len() {
            let named = &self.named;
            self.images_of = (stamp, names.iter().map(|name| named.get(name.as_str()).copied()).collect());
        }
        let images = &self.images_of.1;
        let (ws, hs) = (number(self.sprite, "w"), number(self.sprite, "h"));
        let part = ["src_x", "src_y", "src_w", "src_h"].map(|field| whole(self.sprite, field));
        let framed = self.frames.rows(world, self.sprite, &self.named);
        let (tints, layers) = (whole(self.sprite, "tint"), whole(self.sprite, "layer"));
        let (flip_x, flip_y) = (flag(self.sprite, "flip_x"), flag(self.sprite, "flip_y"));
        let covers = flag(self.sprite, "cover");
        let borders = ["left", "right", "top", "bottom"].map(|side| whole(self.slice, side));
        // The quads drawn a quarter turn for a frame turned on its page, by the order made.
        let quarters = &mut self.quarters;
        quarters.clear();
        for (row, entity) in world.entities(self.sprite).enumerate() {
            let Some(at) = world.row(entity, self.transform) else { continue };
            // A frame is drawn from its page's picture.
            let image = match framed[row] {
                Some(frames::Row { framed, picture }) if framed.page > 0 => picture,
                _ => images[row],
            };
            let Some(image) = image else { continue };
            let picture = &self.pictures[image as usize];
            let (width, height) = (picture.width as f32, picture.height as f32);
            let spread = picture.spread();
            let src = part.map(|column| column[row]);
            // A sprite is one piece, or with `Slice` up to nine.
            let borders =
                row_of(entity, self.slice).map_or([0.0; 4], |cut| borders.map(|side| side[cut] as f32));
            let wrap = row_of(entity, self.repeat).is_some();
            // A repeat reads the whole page: a repeated frame is never drawn wrong, only
            // refused (E0533) at the end of the step.
            if wrap && framed[row].is_some() {
                continue;
            }
            let flip = (flip_x[row], flip_y[row]);
            // A frame trimmed, turned or with a pivot: worked out on its first picture.
            if let Some(frames::Row { framed, .. }) = framed[row].filter(|row| !row.framed.plain()) {
                if unseen(entity) {
                    continue;
                }
                let asked = frames::Asked { src, size: (ws[row], hs[row]), borders, flip };
                frames::pieces(&framed, (width, height), asked, |piece| {
                    let quad = Quad {
                        image: Some(image),
                        uv: piece.uv,
                        ..Quad::flat(xs[at], ys[at], piece.size.0, piece.size.1, color(tints[row]))
                    };
                    let quad = turned(entity, quad, piece.offset);
                    let quad = match piece.turned {
                        false => quad,
                        true => {
                            let rotation = quad.rotation + std::f32::consts::FRAC_PI_2;
                            Quad { w: quad.h, h: quad.w, rotation, ..quad }
                        }
                    };
                    let made = count.get();
                    push(layers[row], entity, quad);
                    if piece.turned && count.get() != made {
                        quarters.push(made);
                    }
                });
                continue;
            }
            let [left, top, w, h] = match framed[row] {
                Some(frame) => frames::within(frame.framed.rect, src),
                None => {
                    let [left, top, w, h] = src.map(|side| side as f32);
                    let part = [
                        left,
                        top,
                        if w > 0.0 { w } else { width - left },
                        if h > 0.0 { h } else { height - top },
                    ];
                    if covers[row] {
                        slice::covered(part, (ws[row], hs[row]))
                    } else {
                        part
                    }
                }
            };
            let size = (if ws[row] > 0.0 { ws[row] } else { w }, if hs[row] > 0.0 { hs[row] } else { h });
            let spread = (spread.0 as f32, spread.1 as f32);
            let cut = slice::Cut { size, part: [left, top, w, h], image: spread, borders, flip };
            // A picture in one piece takes the look of a box: its corners cut it.
            let look = looked(entity).filter(|_| borders == [0.0; 4] && !wrap);
            if unseen(entity) {
                continue;
            }
            slice::cells(cut, |cell| {
                let quad = Quad {
                    image: Some(image),
                    uv: cell.uv,
                    wrap,
                    ..Quad::flat(xs[at], ys[at], cell.size.0, cell.size.1, color(tints[row]))
                };
                let quad = turned(entity, quad, cell.offset);
                match look {
                    Some((look, by)) => look.emit(quad, by, |quad| push(layers[row], entity, quad)),
                    None => push(layers[row], entity, quad),
                }
            });
        }

        // A text's letters and a map's tiles are placed from `Transform`, and grow from it.
        let about = |entity: Entity, at: usize, quad: Quad| {
            let by = grown(entity);
            if by == (1.0, 1.0) {
                return quad;
            }
            Quad {
                x: xs[at] + (quad.x - xs[at]) * by.0,
                y: ys[at] + (quad.y - ys[at]) * by.1,
                w: quad.w * by.0,
                h: quad.h * by.1,
                ..quad
            }
        };
        // And a node's letters turn about it, as the interface turned the node.
        let lettered = |entity: Entity, at: usize, quad: Quad| {
            let (quad, turn) = (about(entity, at, quad), spun(entity));
            if turn == 0.0 {
                return quad;
            }
            let ((sin, cos), (x, y)) = (turn.sin_cos(), (quad.x - xs[at], quad.y - ys[at]));
            let rotation = quad.rotation + turn;
            Quad { x: xs[at] + (x * cos - y * sin), y: ys[at] + (x * sin + y * cos), rotation, ..quad }
        };
        // A text the view writes, never the world: the frame rate, measured where shown,
        // and the error that stopped the game.
        let fps = words(self.text, "source").iter().any(|source| source == "fps");
        let rate = if fps { self.rate.to_string() } else { String::new() };
        let error = std::mem::take(&mut self.error);
        let texts = text::Texts {
            world,
            places: (xs, ys),
            text: self.text,
            transform: self.transform,
            shadow: self.shadow,
            rate: &rate,
            error: &error,
            // A text wholly out of its scroll view's sight, or with no alpha left to draw
            // with, is not laid out: every quad of it would be left out.
            hidden: &|entity| {
                clips.as_ref().and_then(|clips| clips.rect(entity, &row_of)).is_some_and(clip::empty)
                    || alpha_of(entity).0 <= 0.0
            },
            #[cfg(feature = "fonts")]
            drawn: &|entity| {
                let by = grown(entity);
                let seen = if row_of(entity, screen).is_some() { ui_scale } else { zoom };
                self.pixels * seen * by.0.abs().max(by.1.abs())
            },
            #[cfg(feature = "fonts")]
            outline: self.outline,
            #[cfg(feature = "fonts")]
            font: self.font,
            wrap: self.wrap,
            #[cfg(feature = "fonts")]
            faces: &self.faces,
            #[cfg(feature = "fonts")]
            pictures: &mut self.pictures,
            #[cfg(feature = "fonts")]
            stale: &mut self.stale,
            #[cfg(feature = "fonts")]
            named: &self.named,
            #[cfg(feature = "fonts")]
            frames: &self.frames,
            broken: &mut self.broken,
        };
        text::letters(texts, |layer, entity, at, quad| push(layer, entity, lettered(entity, at, quad)));
        self.error = error;

        // Tilemaps: only the tiles that can be seen. A map on the screen is seen through
        // the frame itself, any other through the camera.
        let (names, legends, rows) =
            (words(self.tilemap, "image"), words(self.tilemap, "legend"), words(self.tilemap, "rows"));
        let (tiles, layers) = (whole(self.tilemap, "tile"), whole(self.tilemap, "layer"));
        let talls = whole(self.tilemap, "tile_h");
        self.tiles_from = count.get();
        let half = ((view.right - view.left).abs() / 2.0, (view.top - view.bottom).abs() / 2.0);
        let seen = seen.map_or((eye, (half.0 / zoom, half.1 / zoom)), seeing::reach);
        for (row, entity) in world.entities(self.tilemap).enumerate() {
            let Some(at) = world.row(entity, self.transform) else { continue };
            let Some(&image) = self.named.get(names[row].as_str()) else { continue };
            let picture = &self.pictures[image as usize];
            let ((centre, reach), origin) = match world.row(entity, screen) {
                Some(_) => ((middle, half), (xs[at], ys[at])),
                None => (seen, (xs[at], ys[at])),
            };
            let sheet = tilemap::Sheet {
                image,
                width: picture.width,
                height: picture.height,
                spread: picture.spread(),
                tile: tiles[row],
                tall: talls[row],
                #[cfg(feature = "terrain")]
                terrain: self.terrains.iter().find(|(name, _)| *name == names[row]).map(|(_, set)| {
                    let (lines, map) = (self.lines.of(row), (&rows[row], &legends[row]));
                    self.picked.of(entity, (&names[row], set), map.0, lines, map.1)
                }),
                #[cfg(not(feature = "terrain"))]
                terrain: std::marker::PhantomData,
            };
            // The view in the map's own units: a map drawn scaled about its place shows the
            // part of its grid that the view, scaled back, covers.
            let by = grown(entity);
            if by.0 == 0.0 || by.1 == 0.0 {
                continue;
            }
            let back = |seen: f32, at: f32, by: f32| at + (seen - at) / by;
            let (left, right) =
                (back(centre.0 - reach.0, xs[at], by.0), back(centre.0 + reach.0, xs[at], by.0));
            let (bottom, top) =
                (back(centre.1 - reach.1, ys[at], by.1), back(centre.1 + reach.1, ys[at], by.1));
            let window = [left.min(right), bottom.min(top), left.max(right), bottom.max(top)];
            tilemap::layout(&rows[row], self.lines.of(row), &legends[row], sheet, origin, window, |quad| {
                push(layers[row], entity, about(entity, at, quad));
            });
        }

        #[cfg(feature = "terrain")]
        self.picked.drawn();
        // Through an eye that is not the camera, the layers are not drawn or asked.
        if self.looking.is_some() {
            sorted.clear();
        }
        // With an `Order` in the world, each thing's rank stands for its depth and slot.
        #[cfg(feature = "order")]
        let ranked = world.len(self.ordered) > 0 || masking;
        #[cfg(feature = "order")]
        if ranked {
            self.ranks.rank(world, (self.ordered, mask), sorted, depth_of);
        }
        // By layer, then depth, entity slot and the order made (`drawn.rs`): `sorted` stays
        // in the order made, and each quad is moved once, into its place in the batch.
        let places = self.order.of(sorted.len(), |at| {
            let (layer, depth, slot, ..) = sorted[at];
            (layer, depth, slot)
        });
        #[cfg(feature = "order")]
        if ranked {
            self.ranks.unrank(sorted);
        }
        frost_profile::work("quads_built", sorted.len() as u64);
        frost_profile::work("quads_left_out", left_out.get());
        self.quads.clear();
        self.quads.extend(places.iter().map(|at| sorted[*at as usize].4));
        #[cfg(feature = "masks")]
        if masking {
            self.masked.finish(world, mask, places.iter().map(|at| sorted[*at as usize].2));
        }
        clip::spans(places.iter().map(|at| sorted[*at as usize].5), &self.clip_rects, &mut self.clips);
        // Where each layer begins, for the frame graph's passes that draw some of them.
        self.layers.clear();
        for (at, place) in places.iter().enumerate() {
            let layer = sorted[*place as usize].0;
            if self.layers.last().is_none_or(|(last, _)| *last != layer) {
                self.layers.push((layer, at as u32));
            }
        }
        self.glass_blur = blurred.get() * self.pixels;
        #[cfg(feature = "lights2d")]
        self.lit.mark(world, (self.screen, &self.pictures), (sorted, places), &mut self.quads);
    }
}
#[cfg(all(test, feature = "fonts"))]
mod crisp_tests;
#[cfg(all(test, feature = "fonts"))]
mod faces_tests;
#[cfg(all(test, feature = "order"))]
mod order_tests;
#[cfg(test)]
mod tests;

mod viewmodel;
mod visibility;

// Last, so a player without the timings or 2D lights keeps every line above where it was.
#[cfg(feature = "lights2d")]
mod lights2d;
#[cfg(feature = "timings")]
mod timings;
