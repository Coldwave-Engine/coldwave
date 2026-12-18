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

extern "C" {
    fn frost_webgpu_open(width: u32, height: u32, quads: *const c_char, quads_len: usize) -> c_int;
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
    fn frost_webgpu_paint(
        pictures: *const u32,
        factors: *const f32,
        samplers: *const u32,
        skin: *const c_void,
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
    fn frost_webgpu_effect(first: u32, second: u32, uniforms: u32) -> u32;
    fn frost_webgpu_picture(target: u32) -> u32;
    fn frost_webgpu_group_free(group: u32);
    fn frost_webgpu_pipeline(float: c_int, shapes: c_int) -> u32;
    fn frost_webgpu_effect_pipeline(wgsl: *const c_char, wgsl_len: usize, float: c_int, over: c_int) -> u32;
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
        pixels: *const c_void,
        width: u32,
        height: u32,
    ) -> u32;
    fn frost_webgpu_shadow_group(buffer: u32, joints: u32) -> u32;
    fn frost_webgpu_joints(rows: u32) -> u32;
    fn frost_webgpu_write_joints(joints: u32, bytes: *const c_void, size: usize);
    fn frost_webgpu_shadow_pipeline(wgsl: *const c_char, wgsl_len: usize, ground: c_int) -> u32;
    fn frost_webgpu_frame();
    fn frost_webgpu_shown() -> c_int;
    fn frost_webgpu_pipelines_ready(asked: *mut u32) -> u32;
    fn frost_webgpu_pass(
        target: u32,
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
}

#[path = "browser_canvas.rs"]
mod canvas;
pub use canvas::{Reading, Surface, Target};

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

/// A mesh on the graphics device: its corners and its triangles, two buffers on the C
/// side, or a tiled mesh's levels, two each. Its memory there is freed when it is dropped.
#[derive(Debug)]
pub struct Mesh {
    /// One level for a plain mesh, drawn whole; a tiled mesh's, finest first, a tile at a time.
    levels: Vec<Level>,
    /// The bytes of every buffer it has on the device.
    held: u64,
    /// Its paint's bind group.
    paint: u32,
    raster: (bool, bool),
    /// Whether its paint is see-through.
    blends: bool,
    /// What a rewrite packs its corners and triangles into ([`Gfx::rewrite`]).
    packed: Vec<u8>,
    /// Its smoothed normals' buffer and its bytes, for an outline (`outlines.rs`), once
    /// one needs it.
    hull: Option<(u32, u64)>,
}

/// One level of a mesh on the device.
#[derive(Debug)]
struct Level {
    corners: u32,
    indices: u32,
    /// How many corners its triangles name: three a triangle.
    count: u32,
    /// The bytes of one tile's corners; 0 for a plain mesh, whose triangles name corners
    /// in 32 bits (a tile's in 16).
    tile: u64,
    /// The bytes of its corners.
    size: u64,
    /// The bytes of its triangles' buffer.
    room: u64,
}

impl Mesh {
    /// Its levels, holding `held` bytes, drawn with `paint`, whose bind group is `group`.
    fn painted(levels: Vec<Level>, held: u64, group: u32, paint: &crate::Paint<'_>) -> Self {
        let raster = (paint.double_sided, paint.glow_factor[3] > 0.0);
        Self { levels, held, paint: group, raster, blends: paint.blend, packed: Vec::new(), hull: None }
    }

    /// Whether its smoothed normals are on the device, for an outline: [`Gfx::hull`].
    pub fn has_hull(&self) -> bool {
        self.hull.is_some()
    }

    /// How many triangles it has: a tiled mesh, one tile of its finest level.
    pub fn triangles(&self) -> u32 {
        self.levels[0].count / 3
    }

    /// The bytes of every buffer it holds on the device.
    pub fn device_bytes(&self) -> u64 {
        self.held
    }
}

impl Drop for Mesh {
    fn drop(&mut self) {
        for level in &self.levels {
            // SAFETY: plain numbers, which the C side checks against its table.
            unsafe {
                frost_webgpu_buffer_free(level.corners);
                frost_webgpu_buffer_free(level.indices);
            }
        }
        if let Some((hull, _)) = self.hull {
            // SAFETY: a plain number, which the C side checks against its table.
            unsafe { frost_webgpu_buffer_free(hull) };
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
        // SAFETY: the pointer and length describe static text, which the C side reads in the call.
        let failed = unsafe { frost_webgpu_open(width, height, quads.as_ptr().cast(), quads.len()) };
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
    skin: Option<&(Vec<u8>, u32)>,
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
    let (corners, rows) = skin.map_or((std::ptr::null(), 0), |(bytes, rows)| (bytes.as_ptr().cast(), *rows));
    // SAFETY: five numbers and twenty, the samplers when given, and `rows` whole rows of
    // `skin` (or a null pointer and no rows), which the C side reads during the call.
    let painted = unsafe { frost_webgpu_paint(pictures.as_ptr(), factors.as_ptr(), sampling, corners, rows) };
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
    fn material_pictures(&mut self, pictures: &[[u32; crate::stage::PICTURES]; crate::stage::MATERIALS]) {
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

    fn effect(&mut self, reads: [u32; 2], uniforms: u32) -> u32 {
        // SAFETY: plain numbers, which the C side checks against its tables.
        unsafe { frost_webgpu_effect(reads[0], reads[1], uniforms) }
    }

    fn picture(&mut self, target: u32) -> u32 {
        // SAFETY: a plain number, which the C side checks against its table.
        unsafe { frost_webgpu_picture(target) }
    }

    fn free_group(&mut self, group: u32) {
        // SAFETY: a plain number, which the C side checks against its table.
        unsafe { frost_webgpu_group_free(group) };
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
        let [width, height] = data.sky.map_or([1, 1], crate::SkyData::size);
        let pixels = data.sky.map_or(&[0u8; 16][..], |s| s.bytes());
        // SAFETY: plain numbers, which the C side checks against its tables, and
        // width*height*16 live bytes (and a baked game's grid, its own), copied before returning.
        unsafe {
            #[cfg(feature = "baked")]
            images::grid(data, |texels, [w, h, d]| frost_webgpu_baked(texels.as_ptr().cast(), w, h, d));
            frost_webgpu_view(
                buffer,
                shadow,
                spot,
                shade,
                ahead,
                joints,
                atlas,
                pixels.as_ptr().cast(),
                width,
                height,
            )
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

    fn write_joints(&mut self, joints: u32, bytes: &[u8]) {
        // SAFETY: the pointer and length describe `bytes`, which the C side copies during
        // the call and keeps no pointer to.
        unsafe { frost_webgpu_write_joints(joints, bytes.as_ptr().cast(), bytes.len()) };
    }

    fn shadow_pipeline(
        &mut self,
        materials: &[MaterialSpec],
        material: u32,
        skin: bool,
    ) -> Result<u32, GfxError> {
        self.built += 1;
        let mode = crate::raster::Mode { skin, ..crate::raster::Mode::default() };
        let wgsl =
            crate::stage::specialize(crate::stage::module(materials, material, false, Lit::default()), mode);
        let ground: c_int = match material {
            crate::stage::GROUND => 1,
            crate::stage::FAR => 3,
            _ => 0,
        };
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
        // A program without 3D has no mesh pipelines: its arms are left out by the feature
        // itself ([`crate::Three`]), as a guard would change a 3D player's code.
        let meshes: Option<(bool, u32, i32, bool, Lit)> = match kind {
            // 9: the depth reset before a view model (`run/views.rs`), of its own module.
            #[cfg(feature = "3d")]
            PipelineKind::Meshes(..) if mode.reset => Some((true, 0, 9, false, Lit::default())),
            #[cfg(feature = "3d")]
            PipelineKind::Meshes(_, depth, material, lit) => {
                // 3: lit as 0 is, testing depth and writing none (a see-through thing's);
                // 4 and 5: the same, only its far side and only its near side; 7: an
                // outline's hull before its thing, 8 after it (`outlines.rs`).
                let how = match (mode.over, mode.outline) {
                    (true, _) => 3 + mode.side as i32,
                    (false, true) => 7 + i32::from(mode.after),
                    (false, false) => 0,
                };
                Some((*depth, *material, how, mode.hdr, *lit))
            }
            #[cfg(feature = "3d")]
            PipelineKind::Specks(_, depth) => Some((*depth, 0, 1, mode.hdr, Lit::default())),
            // How far ahead each surface is: the four bytes of a number, never light.
            #[cfg(feature = "3d")]
            PipelineKind::Distance(_, depth, material) => Some((*depth, *material, 2, false, Lit::default())),
            _ => None,
        };
        if let Some((depth, material, adds, hdr, lit)) = meshes {
            self.built += 1;
            // The material's functions spliced in: the browser compiles the module.
            let wgsl = match adds {
                9 => crate::stage::RESET.to_owned(),
                _ => crate::stage::specialize(crate::stage::module(materials, material, hdr, lit), mode),
            };
            let float = c_int::from(format == Format::Rgba16Float);
            // SAFETY: the pointer and length describe `wgsl`, alive for the call, which the
            // C side reads during it.
            let made = unsafe {
                // A ground's tiles: 1 in its layers, 2 in its colour.
                let ground = match material {
                    crate::stage::GROUND => 1,
                    crate::stage::GROUND_PLAIN => 2,
                    _ => 0,
                };
                frost_webgpu_mesh_pipeline(
                    wgsl.as_ptr().cast(),
                    wgsl.len(),
                    float,
                    c_int::from(depth),
                    ground,
                    adds,
                    mode.samples,
                    mode.faces,
                    c_int::from(mode.coverage),
                    c_int::from(crate::stage::pictured(kind, materials).is_some()) | images::baked_bit(&mode),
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
            self.owned.made(made, kind, materials);
            return match made {
                u32::MAX => Err(GfxError::Graph {
                    reason: crate::stage::refused(materials, material, "the browser refused it"),
                }),
                pipeline => Ok(pipeline),
            };
        }
        let float = c_int::from(format == Format::Rgba16Float);
        self.built += 1;
        if let PipelineKind::Sky(_) = kind {
            // Nor a sky's ([`crate::Three`]).
            if crate::Three::new().is_none() {
                return Err(GfxError::Graph { reason: "a sky is 3D, and this program has none".to_owned() });
            }
            let wgsl = crate::stage::sky(mode.hdr);
            let float = float | images::baked_bit(&mode);
            // SAFETY: the pointer and length describe `wgsl`, alive for the call, which the
            // C side reads during it.
            return match unsafe {
                frost_webgpu_sky_pipeline(wgsl.as_ptr().cast(), wgsl.len(), float, mode.samples)
            } {
                u32::MAX => {
                    Err(GfxError::Graph { reason: "the browser refused the sky's shader".to_owned() })
                }
                pipeline => Ok(pipeline),
            };
        }
        if let PipelineKind::Effect(..) | PipelineKind::Ring(_) = kind {
            // The effect's function, the engine's or the game's, then what every effect is
            // run with: the browser compiles the module. A ring is laid over its target.
            let (over, name) = match kind {
                PipelineKind::Effect(name, ..) => (0, name.as_str()),
                _ => (1, "outline"),
            };
            let wgsl = match kind {
                PipelineKind::Effect(_, _, whole) => {
                    crate::stage::effect_module(effects, name, format == Format::Rgba16Float, *whole)
                }
                _ => Some(crate::stage::ring_module(format == Format::Rgba16Float)),
            };
            let Some(wgsl) = wgsl else {
                return Err(GfxError::Graph { reason: format!("there is no effect `{name}`") });
            };
            // SAFETY: the pointer and length describe `wgsl`, alive for the call, which the
            // C side reads during it.
            let made = unsafe { frost_webgpu_effect_pipeline(wgsl.as_ptr().cast(), wgsl.len(), float, over) };
            return match made {
                u32::MAX => Err(GfxError::Graph {
                    reason: crate::stage::effect_refused(effects, name, "the browser refused it"),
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
#[path = "browser_images.rs"]
mod images;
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
        let target = match into {
            Dest::Frame(_) => u32::MAX,
            Dest::Target(target) => target,
            Dest::Nothing => u32::MAX - 1, // No colour: the C side's NOTHING.
        };
        // A depth target's number, with the top bit set when the pass clears it first.
        let depth = depth.map_or(u32::MAX, |(target, first)| target | if first { 1 << 31 } else { 0 });
        // SAFETY: `clear` is null or four doubles and `words` four numbers a command, alive for the call.
        unsafe {
            frost_webgpu_pass(
                target,
                depth,
                clear,
                self.words.as_ptr(),
                (self.words.len() / 4) as u32,
                // The top bit set: no later pass draws into these samples.
                multisample.map_or(u32::MAX, |(at, again)| if again { at } else { at | 1 << 31 }),
            )
        };
    }
}
