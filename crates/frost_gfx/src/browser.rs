//! The browser's own WebGPU as the backend, in place of `gfx.rs` and `surface.rs`, when
//! the `webgpu` feature is on and `wgpu` is off. The device calls are in `browser.c`,
//! over Emscripten's `webgpu.h`, and this file is their side of the seam the frame graph
//! runs on (`run.rs`); it gives the backend the same public shape as the `wgpu` one, so
//! callers do not know which one they have.
//! What this backend cannot do, it says: [`Gfx::headless`] returns
//! [`GfxError::Unsupported`], so no [`Target`] ever exists here.
//! The calls into `browser.c` are this crate's only `unsafe`.
#![allow(unsafe_code)]

use std::ffi::{c_char, c_int, c_void};

use crate::batch::{Batch, Filter, MeshData};
use crate::error::GfxError;
use crate::graph::{Compiled, EffectSpec, Format, Graph, Lit, MaterialSpec, PipelineKind};
use crate::run::{BufferUse, Command, Dest, Device, Runner};
use crate::shelf::Pixels;
use crate::texels::Texels;
use crate::window::{Presented, WindowSource};

#[cfg(all(feature = "3d", feature = "jpeg"))]
extern "C" {
    fn frost_webgpu_page_image(
        name: *const c_char,
        of: *mut u32,
        levels: u32,
        colour: c_int,
        wgsl: *const c_char,
        length: usize,
    ) -> u32;
}
#[cfg(feature = "baked")]
extern "C" {
    fn frost_webgpu_relight_open(source: *const c_char, length: usize) -> u32;
    fn frost_webgpu_relight_scene(words: *const c_void, bytes: usize);
    fn frost_webgpu_relight_grid(floats: *const c_void, bytes: usize);
    fn frost_webgpu_baked_slice(texels: *const c_void, width: u32, height: u32, z: u32);
    fn frost_webgpu_relight(
        frame: *const c_void,
        size: usize,
        steps: *const c_void,
        bytes: usize,
        at: *const u32,
        count: u32,
    ) -> u32;
}
extern "C" {
    fn frost_webgpu_open(width: u32, height: u32, texts: *const c_char, texts_len: usize) -> c_int;
    fn frost_webgpu_resize(width: u32, height: u32);
    fn frost_webgpu_image(
        of: *mut u32,
        levels: u32,
        texels: c_int,
        pixels: *const c_void,
        linear: c_int,
    ) -> u32;
    fn frost_webgpu_has_texels(texels: c_int) -> c_int;
    fn frost_webgpu_image_free(picture: u32);
    fn frost_webgpu_image_from(picture: u32, level: u32) -> u32;
    fn frost_webgpu_paint(
        pictures: *const u32,
        factors: *const f32,
        samplers: *const u32,
        skin: *const c_void,
        skin_wide: u32,
        skin_rows: u32,
    ) -> u32;
    fn frost_webgpu_cull_open(
        source: *const c_char,
        length: usize,
        args: *const c_char,
        args_length: usize,
    ) -> u32;
    fn frost_webgpu_cull(from: u32, to: u32, bytes: *const c_void, size: usize, runs: u32, count: u32)
        -> u32;
    fn frost_webgpu_cull_clear();
    fn frost_webgpu_copy(from: u32, to: u32, read: u64, write: u64, bytes: u64);
    fn frost_webgpu_buffer(bytes: u64, usage: c_int) -> u32;
    fn frost_webgpu_write(buffer: u32, offset: u64, bytes: *const c_void, size: usize);
    fn frost_webgpu_buffer_free(buffer: u32);
    fn frost_webgpu_uniforms(buffer: u32) -> u32;
    #[cfg(feature = "lights2d")]
    fn frost_webgpu_lights(bytes: *const c_void, size: usize);
    fn frost_webgpu_target(kind: c_int, width: u32, height: u32, samples: u32, canvas: c_int) -> u32;
    fn frost_webgpu_target_free(target: u32);
    fn frost_webgpu_effect(first: u32, second: u32, third: u32, uniforms: u32) -> u32;
    fn frost_webgpu_picture(target: u32) -> u32;
    fn frost_webgpu_group_free(group: u32);
    fn frost_webgpu_pipeline(float: c_int, shapes: c_int) -> u32;
    fn frost_webgpu_effect_pipeline(wgsl: *const c_char, wgsl_len: usize, float: c_int, how: c_int) -> u32;
    fn frost_webgpu_mesh_pipeline(
        wgsl: *const c_char,
        wgsl_len: usize,
        float: c_int,
        depth: c_int,
        ground: c_int,
        adds: c_int,
        samples: u32,
        faces: u32,
        coverage: c_int,
        pictured: c_int,
    ) -> u32;
    fn frost_webgpu_sky_pipeline(wgsl: *const c_char, wgsl_len: usize, float: c_int, samples: u32) -> u32;
    #[cfg(feature = "baked")]
    fn frost_webgpu_baked(texels: *const c_void, width: u32, height: u32, depth: u32);
    fn frost_webgpu_view(
        buffer: u32,
        shadow: u32,
        spot: u32,
        shade: u32,
        ahead: u32,
        joints: u32,
        atlas: u32,
    ) -> u32;
    fn frost_webgpu_shadow_group(buffer: u32, joints: u32) -> u32;
    fn frost_webgpu_joints(rows: u32) -> u32;
    fn frost_webgpu_write_joints(joints: u32, first: u32, bytes: *const c_void, size: usize);
    fn frost_webgpu_shadow_pipeline(wgsl: *const c_char, wgsl_len: usize, ground: c_int) -> u32;
    fn frost_webgpu_frame();
    fn frost_webgpu_shown() -> c_int;
    fn frost_webgpu_pipelines_ready(asked: *mut u32) -> u32;
    fn frost_webgpu_pass(
        target: u32,
        beside: u32,
        depth: u32,
        clear: *const f64,
        commands: *const u32,
        count: u32,
        multisample: u32,
    );
    fn frost_webgpu_submit();
}

/// The longest side of an image: what every WebGPU device allows without being asked
/// for more.
const MAX_SIDE: u32 = 8192;

/// A graphics device that draws frames through the game's frame graph, into the page's
/// canvas.
#[derive(Debug)]
pub struct Gfx {
    browser: Browser,
    /// The frame graph, compiled and made ready on the device.
    pub(crate) runner: Runner,
}

/// The browser's side of the seam (see `run.rs`): the calls into `browser.c`.
#[derive(Debug, Default)]
struct Browser {
    prepass: crate::prepass::Prepass,
    /// Each target's pixels, by its number, for the prepass's choice.
    pixels: std::collections::HashMap<u32, u64>,
    culling: bool,
    file_samplers: bool,
    /// A pass's commands as `browser.c` reads them, four numbers each, kept between
    /// passes so a pass does not allocate.
    words: Vec<u32>,
    /// How many pipelines were asked of the browser.
    built: usize,
    owned: crate::stage::Owned, // A material's own pictures (`stage::Owned`).
    #[cfg(feature = "baked")]
    baked: images::Held,
}

#[path = "browser_canvas.rs"]
mod canvas;
pub use canvas::{Reading, Surface, Target};
use images::Level;
pub use images::Mesh;

/// Where a pass draws on this backend: the canvas, which is the only place there is.
struct Canvas;

/// A picture on the graphics device, for quads to be filled with. Its memory on the
/// device is freed when it is dropped.
#[derive(Debug)]
pub struct Image {
    /// The picture's number in `browser.c`.
    picture: u32,
    /// Its layer, its shelf's number on the C side plus one, and whether the shelf has
    /// levels (`shelf::Seen`).
    placed: (u32, u32, bool),
    width: u32,
    height: u32,
}

impl Drop for Mesh {
    fn drop(&mut self) {
        // SAFETY: plain numbers, which the C side checks against its tables.
        unsafe {
            for level in &self.levels {
                frost_webgpu_buffer_free(level.corners);
                frost_webgpu_buffer_free(level.indices);
            }
            if let Some((hull, _)) = self.hull {
                frost_webgpu_buffer_free(hull);
            }
            frost_webgpu_group_free(self.painted_with());
        }
    }
}

/// What `frost_webgpu_buffer` is asked to make a buffer for.
const VERTICES: c_int = 0;
const UNIFORMS: c_int = 1;
const INDICES: c_int = 2;

impl Drop for Image {
    fn drop(&mut self) {
        // SAFETY: a plain number, which the C side checks against its table.
        unsafe { frost_webgpu_image_free(self.picture) };
    }
}

impl Gfx {
    /// The kinds of blocks a picture can be held in on this device, the best first: those
    /// the page asked for of what the adapter has.
    pub fn blocks(&self) -> impl Iterator<Item = Texels> {
        // SAFETY: a plain number; the device exists, as in `packed`.
        Texels::BLOCKS.into_iter().filter(|texels| unsafe { frost_webgpu_has_texels(*texels as c_int) } != 0)
    }

    /// [`Gfx::texture`] with the levels already in `texels`, which the device must have
    /// ([`Gfx::blocks`]) and the picture's size must fit ([`Texels::holds`]).
    pub fn packed(
        &self,
        width: u32,
        height: u32,
        levels: &[&[u8]],
        texels: Texels,
        filter: Filter,
    ) -> Result<Image, GfxError> {
        self.put(&Pixels { width, height, levels, texels, filter }, 0)
    }

    /// Puts `pixels` on a shelf of its class with room for `room` (`shelf.rs`), or on a
    /// shelf of its own of one layer with `room` 0, for meshes.
    pub(super) fn put(
        &self,
        &Pixels { width, height, levels, texels, filter }: &Pixels<'_>,
        room: u32,
    ) -> Result<Image, GfxError> {
        if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
            return Err(GfxError::BadSize { width, height, max: MAX_SIDE });
        }
        crate::texels::levels_fit(width, height, levels, texels)?;
        if texels != Texels::Rgba8 && !self.blocks().any(|had| had == texels) {
            return Err(GfxError::Unsupported { what: "a picture in blocks of this kind" });
        }
        let pixels: Vec<u8> = levels.concat();
        // SAFETY: `of` is five numbers, which the C side reads and writes during the call, and
        // `pixels` every level's bytes one after another, checked above, which it reads. The
        // device exists: only `windowed` makes a `Gfx`.
        let linear = c_int::from(filter == Filter::Linear);
        let (mut of, count) = ([width, height, room, 0, 0], levels.len() as u32);
        let picture = unsafe {
            frost_webgpu_image(of.as_mut_ptr(), count, texels as c_int, pixels.as_ptr().cast(), linear)
        };
        match picture {
            0 => Err(GfxError::Surface { reason: "there is no memory for another image".to_owned() }),
            picture => Ok(Image { picture, placed: (of[3], of[4], count > 1), width, height }),
        }
    }

    /// The picture `image`, one made by [`Gfx::poured`], from its level `level` down, as the
    /// `wgpu` backend's `Gfx::from_level` does; the white pixel's when there is no memory.
    pub fn from_level(&self, image: &Image, level: u32) -> Image {
        // SAFETY: plain numbers, which the C side checks against its tables.
        let picture = unsafe { frost_webgpu_image_from(image.picture, level) };
        let (width, height) = ((image.width >> level).max(1), (image.height >> level).max(1));
        Image { picture, placed: image.placed, width, height }
    }

    /// [`Gfx::read_by_page`]'s call: `of` as [`Gfx::put`] has it.
    #[cfg(all(feature = "3d", feature = "jpeg"))]
    fn page_image(name: &std::ffi::CStr, of: &mut [u32; 5], levels: u32, colour: bool, wgsl: &str) -> u32 {
        let (colour, text) = (c_int::from(colour), wgsl.as_ptr().cast());
        // SAFETY: `name` ends in a zero, `of` is five numbers and `text` is `wgsl`: all are read,
        // and `of` written, during the call. The device exists: only `windowed` makes a `Gfx`.
        unsafe { frost_webgpu_page_image(name.as_ptr(), of.as_mut_ptr(), levels, colour, text, wgsl.len()) }
    }

    /// Takes the WebGPU device the page prepared and configures the page's canvas, `width` by `height`
    /// pixels, in the format the browser prefers. Frames are shown with the browser's vsync. The quads'
    /// pipeline is asked for here. The page has one canvas, so `window` only says that there is one. Each
    /// write goes straight to the browser, so `done_when_submitted` changes nothing here.
    pub fn windowed(
        _window: impl WindowSource,
        width: u32,
        height: u32,
        _done_when_submitted: bool,
    ) -> Result<(Self, Surface), GfxError> {
        let quads = crate::QUADS;
        #[cfg(feature = "lights2d")]
        let quads = crate::lit2d::module(quads);
        let texts = format!("{quads}\0{}", crate::whose::plain().join("\0"));
        // SAFETY: the pointer and length describe text alive for the call, in which it is read.
        let failed = unsafe { frost_webgpu_open(width, height, texts.as_ptr().cast(), texts.len()) };
        let reason = match failed {
            0 => {
                let graph = Graph::implicit()
                    .compile()
                    .map_err(|error| GfxError::Graph { reason: error.to_string() })?;
                let mut browser = Browser::default();
                let runner = Runner::new(&mut browser, graph)?;
                let surface = Surface { size: (width, height), configured: (width, height) };
                return Ok((Self { browser, runner }, surface));
            }
            1 => "the page passed no WebGPU device",
            2 => "the page has no canvas with the id \"canvas\"",
            3 => "the browser named no canvas format",
            4 => "a shader was refused",
            _ => "there is no memory for images",
        };
        Err(GfxError::Surface { reason: reason.to_owned() })
    }

    /// Asks now for the variants of the lit pipelines the game can draw with (its warm
    /// list, [`crate::Warm`]), so none is made while it plays: a game that loads calls it before
    /// its first picture, and every graph used after is warmed with the same list.
    pub fn warm(&mut self, warm: crate::Warm) {
        self.runner.warm(&mut self.browser, warm);
    }

    /// Draws every frame from now on through `graph`: compiles it and asks for its
    /// pipelines, which the browser builds beside the page. A graph that does not compile
    /// is refused ([`GfxError::Graph`]) and the graph drawn until now stays. The graph in
    /// use again costs nothing.
    pub fn use_graph(&mut self, graph: &Graph) -> Result<(), GfxError> {
        let compiled = graph.compile().map_err(|error| GfxError::Graph { reason: error.to_string() })?;
        if compiled == *self.runner.graph() {
            return Ok(());
        }
        let mut runner = Runner::new(&mut self.browser, compiled)?;
        runner.warm(&mut self.browser, self.runner.warm_list());
        runner.points = self.runner.points;
        std::mem::replace(&mut self.runner, runner).free(&mut self.browser);
        Ok(())
    }

    /// The frame graph as compiled: the passes that run, those culled, the textures the
    /// targets share and the pipelines.
    pub fn graph(&self) -> &Compiled {
        self.runner.graph()
    }

    /// The draw calls each pass that runs made in the last frame drawn, in the order
    /// [`Self::graph`] has them; empty before a frame is drawn.
    pub fn pass_draws(&self) -> &[u32] {
        self.runner.drawn()
    }

    /// The milliseconds each pass that runs took on the CPU in the last frame drawn
    /// (recording its commands and handing them to the device; not the GPU's time), in
    /// the order [`Self::graph`] has them; empty before a frame is drawn.
    pub fn pass_times(&self) -> &[f64] {
        self.runner.took()
    }

    /// How many pipelines were asked of the browser since the canvas was opened. Every one
    /// is asked for when the graph is made ready; drawing never asks for one.
    pub fn pipelines_built(&self) -> usize {
        self.browser.built
    }

    /// How many of the pipelines asked for are built, and how many were asked for. The
    /// browser builds them beside the page (`browser_later.h`): first those a frame draws
    /// with, then the rest once a picture is shown.
    pub fn pipelines_ready(&mut self) -> (usize, usize) {
        let mut asked = 0;
        // SAFETY: `asked` is a number the call writes, alive for it.
        let ready = unsafe { frost_webgpu_pipelines_ready(&mut asked) };
        (ready as usize, asked as usize)
    }

    /// Draws the batch through the frame graph into the canvas, one instanced draw call
    /// for each run of quads that share an image, and leaves the frame for the browser
    /// to show when its frame callback returns.
    pub fn present(
        &mut self,
        surface: &mut Surface,
        batch: &Batch<'_>,
        images: &[Image],
        meshes: &[Mesh],
    ) -> Result<Presented, GfxError> {
        if surface.size.0 == 0 || surface.size.1 == 0 {
            return Ok(Presented::Skipped);
        }
        if surface.configured != surface.size {
            // SAFETY: plain numbers; the device and canvas were set up by `windowed`,
            // without which no `Surface` exists.
            unsafe { frost_webgpu_resize(surface.size.0, surface.size.1) };
            surface.configured = surface.size;
        }
        // SAFETY: no pointer; the canvas was set up by `windowed`.
        unsafe { frost_webgpu_frame() };
        self.runner.frame(&mut self.browser, &Canvas, surface.size, batch, images, meshes);
        // A frame drawn with a pipeline not built yet leaves the canvas as it was, and is not
        // shown (`browser_later.h`). SAFETY: no arguments.
        let shown = self.runner.shown(unsafe { frost_webgpu_shown() } != 0);
        Ok(if shown { Presented::Shown } else { Presented::Skipped })
    }
}

impl Gfx {
    /// Puts a mesh on the device. Fails with [`GfxError::Graph`] for one whose triangles
    /// are not whole or name a corner it does not have.
    pub fn mesh(&mut self, data: &MeshData, paint: &crate::Paint<'_>) -> Result<Mesh, GfxError> {
        self.runner.forget_shadows();
        crate::batch::check_mesh(data)?;
        // What its paint draws with is made now, as it loads (`run/warm.rs`).
        let needs =
            crate::Warm { masked: paint.glow_factor[3] > 0.0, over: paint.blend, ..Default::default() };
        self.runner.warm(&mut self.browser, needs);
        let skin = crate::skin::corner_texels(data);
        #[cfg(feature = "mirror")]
        let paint = &self.runner.mirrored(paint);
        let painted = paint_group(paint, self.browser.file_samplers, skin.as_ref())?;
        let indices: Vec<u8> = data.indices.iter().flat_map(|index| index.to_le_bytes()).collect();
        let packed = data.corners();
        let (corners, indices_made) = (filled(&packed, VERTICES), filled(&indices, INDICES));
        let size = (packed.len() as u64).next_multiple_of(4);
        let skin_bytes = skin.as_ref().map_or(0, |(bytes, _)| bytes.len() as u64);
        let held = size + (indices.len() as u64).next_multiple_of(4) + PAINT_BYTES + skin_bytes;
        let room = (indices.len() as u64).next_multiple_of(4);
        let level =
            Level { corners, indices: indices_made, count: data.indices.len() as u32, tile: 0, size, room };
        Ok(Mesh::painted(vec![level], held, painted, paint))
    }

    /// Writes `data`'s corners and triangles over those of `mesh`, as the `wgpu` backend's
    /// `Gfx::rewrite` does: into its buffers while they have room, else into larger ones.
    pub fn rewrite(&mut self, mesh: &mut Mesh, data: &MeshData) -> Result<(), GfxError> {
        self.runner.forget_shadows();
        self.rewrite_unshadowed(mesh, data)
    }

    /// [`Gfx::rewrite`] for a mesh no shadow map holds, one drawn with the specks alone (a
    /// ribbon's): what the shadow maps keep is kept.
    pub fn rewrite_unshadowed(&mut self, mesh: &mut Mesh, data: &MeshData) -> Result<(), GfxError> {
        crate::batch::check_rewrite(
            data,
            mesh.levels.len(),
            mesh.levels.first().map_or(1, |level| level.tile),
        )?;
        let Mesh { levels, packed, held, hull, .. } = mesh;
        let level = &mut levels[0];
        data.corners_into(packed);
        *held += write_over((&mut level.corners, &mut level.size), packed, VERTICES);
        data.indices_into(packed);
        *held += write_over((&mut level.indices, &mut level.room), packed, INDICES);
        level.count = data.indices.len() as u32;
        // An outline's smoothed normals follow the corners.
        if let Some((buffer, size)) = hull {
            data.smoothed_into(packed);
            *held += write_over((buffer, size), packed, VERTICES);
        }
        Ok(())
    }

    /// Puts a tiled mesh on the device, painted with `paint`: each level a buffer of every
    /// tile's corners and one of the triangles they share. Fails with [`GfxError::Graph`]
    /// for one whose tiles or triangles are not whole or name a corner a tile has not.
    pub fn tiled(&mut self, levels: &[crate::TileLevel], paint: &crate::Paint<'_>) -> Result<Mesh, GfxError> {
        self.runner.forget_shadows();
        crate::tiles::check_tiles(levels)?;
        #[cfg(feature = "mirror")]
        let paint = &self.runner.mirrored(paint);
        let painted = paint_group(paint, self.browser.file_samplers, None)?;
        let mut held = PAINT_BYTES;
        let mut made = Vec::with_capacity(levels.len());
        for level in levels {
            let indices: Vec<u8> = level.indices.iter().flat_map(|index| index.to_le_bytes()).collect();
            let size = (level.packed.len() as u64).next_multiple_of(4);
            held += size + (indices.len() as u64).next_multiple_of(4);
            made.push(Level {
                corners: filled(&level.packed, VERTICES),
                indices: filled(&indices, INDICES),
                count: level.indices.len() as u32,
                tile: u64::from(level.corners) * crate::tiles::GROUND_CORNER_BYTES,
                size,
                room: (indices.len() as u64).next_multiple_of(4),
            });
        }
        Ok(Mesh::painted(made, held, painted, paint))
    }

    /// Puts `mesh`'s smoothed normals on the device, from `data`, what it was made from:
    /// what an outline of a thing drawn with it needs (`outlines.rs`), and only that.
    pub fn hull(&mut self, mesh: &mut Mesh, data: &MeshData) {
        if mesh.hull.is_some() || mesh.levels.len() != 1 || mesh.levels[0].tile != 0 {
            return;
        }
        let mut bytes = Vec::new();
        data.smoothed_into(&mut bytes);
        let size = (bytes.len() as u64).next_multiple_of(4);
        mesh.held += size;
        mesh.hull = Some((filled(&bytes, VERTICES), size));
    }
}

/// The bytes of a part's factors on the C side: twenty numbers.
const PAINT_BYTES: u64 = 80;

/// A part's paint as a bind group on the C side, with a skinned mesh's corners' joints
/// (`skin.rs`: whole rows, and how many).
fn paint_group(
    paint: &crate::Paint<'_>,
    file_samplers: bool,
    skin: Option<&(Vec<u8>, [u32; 2])>,
) -> Result<u32, GfxError> {
    let picture = |image: Option<&Image>| image.map_or(0, |image| image.picture);
    let pictures = [
        picture(paint.base),
        picture(paint.normal),
        picture(paint.surface),
        picture(paint.glow),
        picture(paint.occlusion),
    ];
    let factors = paint.numbers();
    let samplers = paint.samplers.map(crate::Sampler::numbers);
    let sampling = if file_samplers { samplers.as_ptr().cast() } else { std::ptr::null() };
    let (corners, [wide, rows]) =
        skin.map_or((std::ptr::null(), [0; 2]), |(bytes, size)| (bytes.as_ptr().cast(), *size));
    // SAFETY: five numbers and twenty, the samplers when given, and `rows` rows of `wide` texels
    // of `skin` (or a null pointer and no rows), which the C side reads during the call.
    let painted =
        unsafe { frost_webgpu_paint(pictures.as_ptr(), factors.as_ptr(), sampling, corners, wide, rows) };
    if painted == u32::MAX {
        return Err(GfxError::Surface { reason: "the browser refused a mesh's paint".to_owned() });
    }
    #[cfg(feature = "mirror")]
    let painted = painted | u32::from(paint.mirror) << 31; // a mirror's part: `images::Part`
    Ok(painted)
}

/// A buffer on the C side for `usage` holding `bytes`, its size rounded up to whole words.
/// Writes `bytes`, whole words, at the start of the buffer of `size` bytes when it has
/// room, else into a buffer for `usage` made for them in its place (the old one freed);
/// returns how many bytes larger that one is.
fn write_over((buffer, size): (&mut u32, &mut u64), bytes: &[u8], usage: c_int) -> u64 {
    if bytes.len() as u64 <= *size {
        // SAFETY: the buffer is one of ours with room for the bytes, which the C side copies.
        unsafe { frost_webgpu_write(*buffer, 0, bytes.as_ptr().cast(), bytes.len()) };
        return 0;
    }
    let grown = (bytes.len() as u64).next_multiple_of(4);
    // SAFETY: plain numbers, which the C side checks against its table.
    unsafe { frost_webgpu_buffer_free(*buffer) };
    let more = grown - *size;
    (*buffer, *size) = (filled(bytes, usage), grown);
    more
}

fn filled(bytes: &[u8], usage: c_int) -> u32 {
    let mut padded = bytes.to_vec();
    padded.resize(bytes.len().next_multiple_of(4), 0);
    // SAFETY: plain numbers, then a pointer and length that describe `padded`, which the C
    // side copies during the call.
    unsafe {
        let buffer = frost_webgpu_buffer(padded.len() as u64, usage);
        frost_webgpu_write(buffer, 0, padded.as_ptr().cast(), padded.len());
        buffer
    }
}

impl Device for Browser {
    type View = Canvas;
    type Image = Image;
    type Mesh = Mesh;
    fn placed(image: &Image) -> (u32, u32, bool) {
        image.placed
    }
    fn window(_: &Canvas) -> bool {
        true
    }
    fn paint(mesh: &Mesh) -> (bool, bool) {
        mesh.raster
    }
    fn blends(mesh: &Mesh) -> bool {
        mesh.blends
    }
    fn samplers(&mut self, enabled: bool) {
        self.file_samplers = enabled;
    }
    fn own_pictures(&mut self, pictures: &crate::stage::OwnPictures) {
        self.owned.set(pictures);
    }

    fn buffer(&mut self, bytes: u64, usage: BufferUse) -> u32 {
        if usage == BufferUse::MeshInstances && !self.culling {
            let (source, args) = (crate::cull::SHADER, crate::cull::ARGUMENTS);
            // SAFETY: both strings live through the call; C compiles them and keeps no pointer.
            self.culling = unsafe {
                frost_webgpu_cull_open(source.as_ptr().cast(), source.len(), args.as_ptr().cast(), args.len())
            } != 0;
            self.built += usize::from(self.culling) * 2;
        }
        // SAFETY: plain numbers; the device exists, since only `windowed` makes a `Gfx`.
        let usage = match usage {
            BufferUse::Uniform => UNIFORMS,
            BufferUse::Instances => VERTICES,
            BufferUse::MeshInstances => 3,
        };
        unsafe { frost_webgpu_buffer(bytes, usage) }
    }

    fn compute_culling(&self) -> bool {
        self.culling
    }
    fn cull(&mut self, from: u32, to: u32, plan: &crate::cull::Plan) -> bool {
        // SAFETY: the handles are live and the plan's bytes stay alive for the call.
        let done = unsafe {
            frost_webgpu_cull(from, to, plan.bytes.as_ptr().cast(), plan.bytes.len(), plan.runs, plan.count)
        } != 0;
        if done {
            frost_profile::count("mesh_cull_bytes", plan.bytes.len() as u64);
            frost_profile::count("mesh_cull_candidates", u64::from(plan.count));
        }
        done
    }
    fn compact(&mut self, from: u32, to: u32, slots: &[usize]) {
        // SAFETY: no arguments; forget the previous pass's counts before CPU selection.
        unsafe { frost_webgpu_cull_clear() };
        crate::run::instances::copy_slots(self, from, to, slots);
    }
    fn write_at(&mut self, buffer: u32, offset: u64, bytes: &[u8]) {
        frost_profile::work("buffer_bytes", bytes.len() as u64);
        // SAFETY: the pointer and length describe `bytes`, which the C side copies during
        // the call and keeps no pointer to.
        unsafe { frost_webgpu_write(buffer, offset, bytes.as_ptr().cast(), bytes.len()) };
    }

    fn copy_buffer(&mut self, from: u32, to: u32, read: u64, write: u64, bytes: u64) {
        // SAFETY: handles made by this device, with ranges bounded by their capacities.
        unsafe { frost_webgpu_copy(from, to, read, write, bytes) };
    }

    fn free_buffer(&mut self, buffer: u32) {
        // SAFETY: a plain number, which the C side checks against its table.
        unsafe { frost_webgpu_buffer_free(buffer) };
    }

    fn uniforms(&mut self, buffer: u32) -> u32 {
        // SAFETY: a plain number, which the C side checks against its table.
        unsafe { frost_webgpu_uniforms(buffer) }
    }

    fn target(&mut self, format: Format, width: u32, height: u32, samples: u32, window: bool) -> u32 {
        // SAFETY: plain numbers; the device exists, since only `windowed` makes a `Gfx`.
        let kind = match format {
            Format::Rgba8 => 0,
            Format::Rgba16Float => 1,
            Format::Depth => 2,
            #[cfg(feature = "masks")]
            Format::Stencil => 3,
        };
        let made = unsafe { frost_webgpu_target(kind, width, height, samples, c_int::from(window)) };
        self.pixels.insert(made, u64::from(width) * u64::from(height));
        made
    }

    fn free_target(&mut self, target: u32) {
        // SAFETY: a plain number, which the C side checks against its table.
        unsafe { frost_webgpu_target_free(target) };
        self.pixels.remove(&target);
    }

    fn effect(&mut self, reads: [u32; 3], uniforms: u32) -> u32 {
        // SAFETY: plain numbers, which the C side checks against its tables.
        unsafe { frost_webgpu_effect(reads[0], reads[1], reads[2], uniforms) }
    }

    fn picture(&mut self, target: u32) -> u32 {
        // SAFETY: a plain number, which the C side checks against its table.
        unsafe { frost_webgpu_picture(target) }
    }

    fn free_group(&mut self, group: u32) {
        // SAFETY: a plain number, which the C side checks against its table.
        unsafe { frost_webgpu_group_free(group) };
    }

    #[cfg(feature = "baked")]
    fn relight(&mut self, baked: &crate::Baked) {
        let [w, h, d] = baked.size();
        // SAFETY: the grid's own live bytes, `w * h * d * 8` of them, copied before returning.
        unsafe { frost_webgpu_baked(baked.bytes().as_ptr().cast(), w, h, d) };
        self.baked.grid = Some(baked.shared());
    }

    fn view(
        &mut self,
        buffer: u32,
        shadow: Option<u32>,
        spot: Option<u32>,
        atlas: Option<u32>,
        [shade, ahead]: [Option<u32>; 2],
        joints: u32,
        data: crate::run::Read<'_>,
    ) -> u32 {
        let [shadow, spot, atlas, shade, ahead] =
            [shadow, spot, atlas, shade, ahead].map(|target| target.unwrap_or(u32::MAX));
        #[cfg(not(feature = "baked"))]
        let _ = data;
        // SAFETY: plain numbers, which the C side checks against its tables (and a baked
        // game's grid, its own live bytes, copied before returning).
        unsafe {
            #[cfg(feature = "baked")]
            images::grid(&mut self.baked, data, |texels, [w, h, d]| frost_webgpu_baked(texels, w, h, d));
            frost_webgpu_view(buffer, shadow, spot, shade, ahead, joints, atlas)
        }
    }

    fn shadow_group(&mut self, buffer: u32, joints: u32) -> u32 {
        // SAFETY: plain numbers, which the C side checks against its tables.
        unsafe { frost_webgpu_shadow_group(buffer, joints) }
    }

    fn joints(&mut self, rows: u32) -> u32 {
        // SAFETY: a plain number; the device exists, since only `windowed` makes a `Gfx`.
        unsafe { frost_webgpu_joints(rows) }
    }

    fn write_joints(&mut self, joints: u32, first: u32, bytes: &[u8]) {
        // SAFETY: the pointer and length describe `bytes`, which the C side copies during
        // the call and keeps no pointer to.
        unsafe { frost_webgpu_write_joints(joints, first, bytes.as_ptr().cast(), bytes.len()) };
    }

    fn shadow_pipeline(
        &mut self,
        materials: &[MaterialSpec],
        material: u32,
        mode: crate::raster::Mode,
    ) -> Result<u32, GfxError> {
        self.built += 1;
        let wgsl = crate::whose::meshes(materials, material, (false, Lit::default()), mode);
        let ground = recipe::shadow_ground(material);
        // SAFETY: the pointer and length describe `wgsl`, alive for the call, which the C
        // side reads during it.
        match unsafe { frost_webgpu_shadow_pipeline(wgsl.as_ptr().cast(), wgsl.len(), ground) } {
            u32::MAX => Err(GfxError::Graph {
                reason: crate::stage::refused(materials, material, "the browser refused its shadow pipeline"),
            }),
            pipeline => Ok(pipeline),
        }
    }

    fn pipeline(
        &mut self,
        kind: &PipelineKind,
        materials: &[MaterialSpec],
        effects: &[EffectSpec],
        mode: crate::raster::Mode,
    ) -> Result<u32, GfxError> {
        let format = kind.format();
        if format == Format::Depth || crate::masks::stencil(format) {
            let reason = format!("{kind:?} draws colour into a depth target");
            return Err(GfxError::Graph { reason });
        }
        if let Some(recipe::Meshes { depth, material, adds, hdr, lit }) = recipe::meshes(kind, mode) {
            self.built += 1;
            // The material's functions spliced in: the browser compiles the module.
            let wgsl = match adds {
                9 | 11 => crate::stage::RESET.to_owned(),
                _ => crate::whose::meshes(materials, material, (hdr, lit), mode),
            };
            let float = c_int::from(format == Format::Rgba16Float);
            // SAFETY: the pointer and length describe `wgsl`, alive for the call, which the
            // C side reads during it.
            let made = unsafe {
                frost_webgpu_mesh_pipeline(
                    wgsl.as_ptr().cast(),
                    wgsl.len(),
                    float,
                    c_int::from(depth),
                    recipe::ground(material),
                    // 16 more: see-through, it marks what it covers (`Mode::marks`); a distance
                    // pass's, it draws whole things alone (`Mode::bare`).
                    adds | c_int::from(mode.marks || mode.bare()) << 4,
                    mode.samples,
                    mode.faces,
                    c_int::from(mode.coverage),
                    c_int::from(crate::stage::pictured(kind, materials, effects).is_some())
                        | images::baked_bit(&mode),
                )
            };
            if made != u32::MAX
                && matches!(kind, PipelineKind::Meshes(_, true, 0, _))
                && !(mode.over || mode.coverage || mode.mask || mode.outline || mode.reset)
            {
                // SAFETY: WGSL is alive for the call; C keeps no pointer to it.
                let twin = unsafe {
                    frost_webgpu_mesh_pipeline(
                        wgsl.as_ptr().cast(),
                        wgsl.len(),
                        float,
                        1,
                        0,
                        6,
                        mode.samples,
                        mode.faces,
                        0,
                        images::baked_bit(&mode),
                    )
                };
                if twin == u32::MAX {
                    return Err(GfxError::Graph {
                        reason: "the browser refused the depth prepass".to_owned(),
                    });
                }
                self.prepass.twins.insert(made, twin);
                self.built += 1;
            }
            self.owned.made(made, kind, materials, effects);
            return match made {
                u32::MAX => Err(GfxError::Graph {
                    reason: crate::stage::refused(materials, material, "the browser refused it"),
                }),
                pipeline => Ok(pipeline),
            };
        }
        let float = c_int::from(format == Format::Rgba16Float);
        self.built += 1;
        if let PipelineKind::Sky(_, depth) = kind {
            // Nor a sky's ([`crate::Three`]).
            if crate::Three::new().is_none() {
                return Err(GfxError::Graph { reason: "a sky is 3D, and this program has none".to_owned() });
            }
            let wgsl = crate::stage::sky(mode);
            let float = float | images::baked_bit(&mode);
            // SAFETY: the pointer and length describe `wgsl`, alive for the call, which the
            // C side reads during it.
            return match unsafe {
                frost_webgpu_sky_pipeline(
                    wgsl.as_ptr().cast(),
                    wgsl.len(),
                    float | c_int::from(*depth) << 2,
                    mode.samples,
                )
            } {
                u32::MAX => {
                    Err(GfxError::Graph { reason: "the browser refused the sky's shader".to_owned() })
                }
                pipeline => Ok(pipeline),
            };
        }
        // A function run over a target (an effect, a ring) or on a material's quads.
        if let Some(wgsl) = crate::whose::one_function(kind, materials, effects) {
            let wgsl = wgsl.map_err(|reason| GfxError::Graph { reason })?;
            let how = recipe::one_function(kind, materials, effects);
            // SAFETY: the pointer and length describe `wgsl`, alive for the call, which the
            // C side reads during it.
            let made = unsafe { frost_webgpu_effect_pipeline(wgsl.as_ptr().cast(), wgsl.len(), float, how) };
            self.owned.made(made, kind, materials, effects);
            return match made {
                u32::MAX => Err(GfxError::Graph {
                    reason: crate::stage::one_refused(kind, materials, effects, "the browser refused it"),
                }),
                pipeline => Ok(pipeline),
            };
        }
        let shapes = crate::batch::quads_kind(kind) as c_int;
        // SAFETY: plain numbers. The shader and layouts were made by `frost_webgpu_open`.
        match unsafe { frost_webgpu_pipeline(float, shapes) } {
            u32::MAX => {
                Err(GfxError::Surface { reason: format!("the browser refused the pipeline for {kind:?}") })
            }
            pipeline => Ok(pipeline),
        }
    }

    fn pass(
        &mut self,
        name: &str,
        into: Dest<'_, Canvas>,
        depth: Option<(u32, bool)>,
        clear: Option<[f64; 4]>,
        commands: &[Command],
        things: crate::run::Things<'_, Self>,
        multisample: Option<(u32, bool)>,
    ) {
        crate::run::tally(commands);
        let calls = if let Some((target, true)) = depth {
            let pixels = self.pixels.get(&target).copied().unwrap_or(0);
            self.prepass.prepare(
                commands,
                |mesh| things.1.get(mesh as usize).map_or(0, Mesh::triangles),
                pixels,
            )
        } else {
            0
        };
        if calls > 0 {
            let prepass = std::mem::take(&mut self.prepass.commands);
            self.draw_pass("depth.prepass", Dest::Nothing, depth, None, &prepass, (&[], things.1, &[]), None);
            self.prepass.commands = prepass;
            frost_profile::count("draw_calls", calls);
            frost_profile::count("depth_prepass_draws", calls);
        }
        let depth = depth.map(|(target, clear)| (target, clear && calls == 0));
        self.draw_pass(name, into, depth, clear, commands, things, multisample);
    }

    fn submit(&mut self) {
        // SAFETY: no arguments.
        unsafe { frost_webgpu_submit() };
    }
    #[cfg(feature = "lights2d")]
    fn lights2d(&mut self, bytes: &[u8]) {
        // SAFETY: the pointer and length describe `bytes`, which the C side copies in the call.
        unsafe { frost_webgpu_lights(bytes.as_ptr().cast(), bytes.len()) }
    }
}
// Live light on the card (`relight.rs`), as wgpu's `Gfx::relights` and `relight`.
#[cfg(feature = "baked")]
impl Gfx {
    /// Whether the device traces live light itself: once its pipelines are made.
    pub fn relights(&mut self) -> bool {
        let source = crate::relight::SHADER;
        // SAFETY: the pointer and length describe the shader's text, read during the call.
        *self.browser.baked.relights.get_or_insert_with(
            || unsafe { frost_webgpu_relight_open(source.as_ptr().cast(), source.len()) } != 0,
        )
    }

    /// Hands `job`'s steps to the device, traced and settled before the frame's passes.
    pub fn relight(&mut self, job: &crate::Relit) -> bool {
        if !self.relights() {
            return false;
        }
        let (scene, grid) = (crate::relight::bytes(&job.scene), job.first_grid());
        let (held, [w, h, d]) = (&mut self.browser.baked, job.first.size());
        if held.scene.as_ref().is_none_or(|(_, start)| *start != job.start) {
            // SAFETY: the bake's bytes, `w * h * d * 8` of them, and the grid's floats, copied in the calls.
            unsafe {
                frost_webgpu_baked(job.first.bytes().as_ptr().cast(), w, h, d);
                frost_webgpu_relight_grid(grid.as_ptr().cast(), grid.len() * 4);
            }
            held.grid = Some(job.first.shared());
        }
        if !held.scene.as_ref().is_some_and(|(kept, _)| std::sync::Arc::ptr_eq(kept, &job.scene)) {
            // SAFETY: the scene's bytes, copied in the call.
            unsafe { frost_webgpu_relight_scene(scene.as_ptr().cast(), scene.len()) };
        }
        held.scene = Some((std::sync::Arc::clone(&job.scene), job.start));
        for (z, slice) in job.mirrors.iter().filter(|(_, slice)| slice.len() == w as usize * h as usize * 8) {
            // SAFETY: the slice's bytes, `w * h * 8` of them, copied in the call.
            unsafe { frost_webgpu_baked_slice(slice.as_ptr().cast(), w, h, *z) };
        }
        let (frame, (steps, laid)) =
            (crate::relight::bytes(&job.frame), crate::relight::laid(&job.steps, 256));
        let at: Vec<u32> =
            laid.iter().flat_map(|&(at, size, count)| [at as u32, size as u32, count]).collect();
        let (frame, steps, count) =
            ((frame.as_ptr().cast(), frame.len()), (steps.as_ptr().cast(), steps.len()), laid.len());
        // SAFETY: each pointer and length describes a buffer alive for the call, `at` three numbers a step.
        unsafe { frost_webgpu_relight(frame.0, frame.1, steps.0, steps.1, at.as_ptr(), count as u32) != 0 }
    }
}
#[path = "browser_images.rs"]
mod images;
#[path = "browser_pour.rs"]
mod pour;
pub use pour::Pouring;
#[path = "browser_recipe.rs"]
mod recipe;
#[path = "browser_words.rs"]
mod words;
impl Browser {
    #[allow(clippy::too_many_arguments)]
    fn draw_pass(
        &mut self,
        _name: &str, // The browser's backend times no pass: none of its WebGPU calls write timestamps.
        into: Dest<'_, Canvas>,
        depth: Option<(u32, bool)>,
        clear: Option<[f64; 4]>,
        commands: &[Command],
        things: crate::run::Things<'_, Self>,
        multisample: Option<(u32, bool)>,
    ) {
        words::encode(commands, things, &self.owned, &mut self.words);
        let clear = clear.as_ref().map_or(std::ptr::null(), |clear| clear.as_ptr());
        let (target, beside) = match into {
            Dest::Frame(_) => (u32::MAX, u32::MAX),
            Dest::Target(target) => (target, u32::MAX),
            Dest::Beside(target, beside) => (target, beside),
            Dest::Nothing => (u32::MAX - 1, u32::MAX), // No colour: the C side's NOTHING.
        };
        // A depth target's number, with the top bit set when the pass clears it first.
        let depth = depth.map_or(u32::MAX, |(target, first)| target | if first { 1 << 31 } else { 0 });
        // The top bit set: no later pass draws into these samples.
        let sampled = multisample.map_or(u32::MAX, |(at, again)| if again { at } else { at | 1 << 31 });
        let (words, count) = (self.words.as_ptr(), (self.words.len() / 4) as u32);
        // SAFETY: `clear` is null or four doubles and `words` four numbers a command, alive for the call.
        unsafe { frost_webgpu_pass(target, beside, depth, clear, words, count, sampled) };
    }
}
