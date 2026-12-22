//! The device and the off-screen target: the `wgpu` side of the seam the frame graph runs
//! on (`run.rs`). `wgpu` is touched here and in `surface.rs` only.

use std::future::Future;
use std::pin::pin;
use std::sync::mpsc;
use std::task::{Context, Poll, Waker};

use crate::batch::{padded_row_bytes, unpad_rows, Batch, Filter, INSTANCE_BYTES, SHAPE_BYTES, WRAPPED};
use crate::error::GfxError;
use crate::graph::{Compiled, EffectSpec, Format, Graph, MaterialSpec, PipelineKind};
use crate::mesh::{Drawn, Mesh};
use crate::run::{BufferUse, Command, Dest, Device, Runner};
use crate::shelf::{Pixels, MIXED};
use crate::texels::Texels;

/// Colours are stored as the sRGB bytes they were given, with no conversion either way.
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const BYTES_PER_PIXEL: u32 = 4;

/// A graphics device that draws frames through the game's frame graph, into off-screen
/// targets and into a window when it was opened with one.
#[derive(Debug)]
pub struct Gfx {
    pub(crate) wgpu: Wgpu,
    /// The frame graph, compiled and made ready on the device.
    pub(crate) runner: Runner,
}

/// The `wgpu` side of the seam (see `run.rs`): what the graph's executor asks of a device.
#[derive(Debug)]
pub(crate) struct Wgpu {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    shader: wgpu::ShaderModule,
    uniform_layout: wgpu::BindGroupLayout,
    /// The quads' pipeline layout, and their twin's that mixes shelves.
    pipeline_layout: [wgpu::PipelineLayout; 2],
    /// What an image is bound through.
    pub(crate) image_layout: wgpu::BindGroupLayout,
    /// One white pixel: what a mesh with no cookie reads.
    white: wgpu::BindGroup,
    /// The shelves of the pictures quads are filled with (`gfx/shelves.rs`).
    pub(crate) shelves: std::cell::RefCell<shelves::Shelves>,
    /// One white pixel on a shelf: what a quad with no image samples.
    white_quads: Image,
    /// What every effect reads is bound through, and their sampler.
    effect_layout: wgpu::BindGroupLayout,
    effect_pipeline_layout: wgpu::PipelineLayout,
    pub(crate) soft: wgpu::Sampler,
    /// Whether half-float targets can be rendered, filtered and blended on this device.
    floats: bool,
    pub(crate) file_samplers: bool,
    pub(crate) anisotropy: bool,
    msaa: [bool; 3],
    /// The window's format, when there is a window: each pipeline is built for it too.
    window_format: Option<wgpu::TextureFormat>,
    pub(crate) buffers: Vec<Option<wgpu::Buffer>>,
    pub(crate) groups: Vec<Option<wgpu::BindGroup>>,
    pub(crate) targets: Vec<Option<(wgpu::Texture, wgpu::TextureView)>>,
    /// Each pipeline for off-screen targets, and for the window when there is one.
    pipelines: later::Later,
    /// The pipelines of a material with pictures of its own, and this frame's of each.
    owned: crate::stage::Owned,
    /// What the passes since the last submit recorded.
    encoder: Option<wgpu::CommandEncoder>,
    /// Every pipeline the device has drawn with, with what it drew: a mesh or a picture
    /// by its place, or nothing (an effect). [`Gfx::drew_anew`] says when a frame added one.
    pub(crate) drawn: std::collections::HashSet<(u32, Drew)>,
    /// Whether a draw since [`Gfx::render`] began was the first of its pipeline and thing.
    pub(crate) anew: bool,
    /// How many pipelines the device has built, each format counted.
    pub(crate) built: usize,
    /// What mesh pipelines share, once one was built.
    pub(crate) meshes: Option<crate::mesh::MeshParts>,
    #[cfg(feature = "lights2d")]
    lit: lit::Lit,
    /// The device's timestamps, when it has them (`gfx/timing.rs`).
    pub(crate) timer: Option<timing::Timer>,
    indirect: indirect::Arena,
    prepass: prepass::Prepass,
    gather: Option<gather::Gather>,
    packed: packed::Packed,
    modules: modules::Modules,
    patch: Option<patch::Patch>,
    culler: Option<cull::Culler>,
    /// The baked light's texture and the bytes it holds, when a frame had it.
    #[cfg(feature = "baked")]
    pub(crate) baked: Option<(std::sync::Arc<Vec<u8>>, wgpu::Texture)>,
    /// Live light on the card, once a frame had it (`gfx/relight.rs`).
    #[cfg(feature = "baked")]
    pub(crate) relighter: Option<relight::Relighter>,
    /// Read-back buffers a finished [`Reading`] handed back, for the next to use: a client
    /// that captures every frame does not have the device make one each time.
    spare: Spare,
}
/// What a pipeline drew with, for [`Wgpu::drawn`]: a mesh by its place in the frame's
/// meshes, or a picture by its place in the frame's pictures (0 the white pixel, which an
/// effect's draw counts as).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Drew {
    Mesh(u32),
    Picture(u32),
}
/// Read-back buffers no reading holds, shared with the readings, which may finish on
/// another thread.
type Spare = std::sync::Arc<std::sync::Mutex<Vec<wgpu::Buffer>>>;

/// How many read-back buffers are kept: one being read while the next is drawn into.
const SPARE: usize = 2;

/// Where a frame is drawn on this backend: a view, and whether it is the window's.
pub(crate) struct View {
    pub(crate) view: wgpu::TextureView,
    pub(crate) window: bool,
}

pub use shelves::Image;
pub(crate) use shelves::{plain, view_of};

/// An off-screen colour image to draw into and read back.
#[derive(Debug)]
pub struct Target {
    pub(crate) texture: wgpu::Texture,
    view: wgpu::TextureView,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl Target {
    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }
}

impl Gfx {
    /// Opens the default graphics adapter with no window or screen. The frame graph's
    /// pipelines are built here, so nothing compiles during a frame.
    ///
    /// Fails with [`GfxError::NoAdapter`] on a machine with no usable adapter, which is
    /// normal on a build server; callers that can do without pictures should carry on.
    pub fn headless() -> Result<Self, GfxError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .map_err(|error| GfxError::NoAdapter { reason: error.to_string() })?;
        Self::open(&adapter, None)
    }

    /// Opens a device on an adapter, and makes the implicit frame graph ready on it: for
    /// off-screen targets and, when a window's format is given, for that format too.
    pub(crate) fn open(
        adapter: &wgpu::Adapter,
        window_format: Option<wgpu::TextureFormat>,
    ) -> Result<Self, GfxError> {
        let mut wgpu = Wgpu::open(adapter, window_format)?;
        let graph =
            Graph::implicit().compile().map_err(|error| GfxError::Graph { reason: error.to_string() })?;
        let runner = Runner::new(&mut wgpu, graph)?;
        Ok(Self { wgpu, runner })
    }

    /// Makes now the variants of the lit pipelines the game can draw with (its warm list,
    /// [`crate::Warm`]), so none is made while it plays: a game that loads calls it before
    /// its first picture, and every graph used after is warmed with the same list.
    pub fn warm(&mut self, warm: crate::Warm) {
        self.runner.warm(&mut self.wgpu, warm);
    }

    /// Draws every frame from now on through `graph`: compiles it and builds its
    /// pipelines, so nothing compiles while playing. A graph that does not compile, or
    /// asks for what this device cannot draw, is refused ([`GfxError::Graph`]) and the
    /// graph drawn until now stays. The graph in use again costs nothing.
    pub fn use_graph(&mut self, graph: &Graph) -> Result<(), GfxError> {
        let compiled = graph.compile().map_err(|error| GfxError::Graph { reason: error.to_string() })?;
        if compiled == *self.runner.graph() {
            return Ok(());
        }
        let mut runner = Runner::new(&mut self.wgpu, compiled)?;
        runner.warm(&mut self.wgpu, self.runner.warm_list());
        runner.points = self.runner.points;
        std::mem::replace(&mut self.runner, runner).free(&mut self.wgpu);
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

    /// Whether the device times each pass on the graphics card (`gfx/timing.rs`).
    pub fn times_passes(&self) -> bool {
        timing::has_timestamps(&self.wgpu.device)
    }

    /// Waits until what was put on the device has reached it, so the copies made on the
    /// way are let go: after a large picture, before the next, so that only one picture's
    /// copy is held at a time.
    pub fn settle(&self) {
        self.wgpu.queue.submit([]);
        let _ = self.wgpu.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// Waits as [`Gfx::settle`] does, before the last frame is drawn again as it was (a
    /// film's, [`Gfx::drew_anew`]): what it kept for the next, `taa`'s, is not counted twice.
    pub fn draw_again(&mut self) {
        self.settle();
        self.runner.again();
    }

    /// Waits as [`Gfx::settle`] does and begins a still: the next frame keeps nothing of
    /// the frames drawn before (`taa`'s picture and where it stands aside, which `ssr` is
    /// traced in), so it is the world's picture alone, the same whatever was drawn before:
    /// what a picture read back is. With `taa` it is the frame `taa` starts from, in the
    /// first of its places.
    pub fn still(&mut self) {
        self.settle();
        self.runner.still();
    }

    /// Whether the last frame [`Gfx::render`] drew had a draw that was the device's first of
    /// its pipeline with its mesh or picture. On an Apple card such a frame is not yet the
    /// settled picture: a pipeline's first draws with a thing read its pictures' levels
    /// otherwise, a level apart at the edges of surfaces and more under an outline, and not
    /// the same in every process. One drawn again once the card has finished it is the
    /// picture every later frame is, which a picture read back draws (`Session::pixels`).
    pub fn drew_anew(&self) -> bool {
        self.wgpu.anew
    }

    /// How many pipelines the device has built since it was opened, a pipeline built for
    /// the window's format as well as for targets counting twice. Every one is built when
    /// the graph is made ready; drawing never builds one, which a test holds, so a frame
    /// never waits for a shader to compile.
    pub fn pipelines_built(&self) -> usize {
        self.wgpu.built
    }

    /// How many shader texts the device has parsed since it was opened: one for each text
    /// that differs, however many pipelines are built of it.
    pub fn modules_parsed(&self) -> usize {
        self.wgpu.modules.parsed
    }

    /// How many of the pipelines asked for are built, and how many were asked for: they
    /// are built beside the caller (`gfx/later.rs`), and the first pass drawn waits for
    /// them all. Each counts once, whatever formats it is built for.
    pub fn pipelines_ready(&mut self) -> (usize, usize) {
        self.wgpu.pipelines.ready()
    }

    /// Makes an off-screen colour target. Its contents are undefined until the first frame.
    pub fn target(&self, width: u32, height: u32) -> Result<Target, GfxError> {
        let device = &self.wgpu.device;
        let max = device.limits().max_texture_dimension_2d;
        if width == 0 || height == 0 || width > max || height > max {
            return Err(GfxError::BadSize { width, height, max });
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("frost target"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Held::Target.add(held::texture_bytes(&texture));
        Ok(Target { texture, view, width, height })
    }

    /// Puts a picture on the device: `width` by `height` pixels as RGBA bytes, top row
    /// first, sRGB with straight (not premultiplied) alpha. `filter` is how it is sampled
    /// from then on.
    ///
    /// Fails with [`GfxError::BadSize`] for a side of zero or one longer than the device
    /// allows, and with [`GfxError::PixelCount`] when `pixels` is not `width * height * 4`
    /// bytes.
    pub fn image(&self, width: u32, height: u32, pixels: &[u8], filter: Filter) -> Result<Image, GfxError> {
        let levels: &[&[u8]] = &[pixels];
        let pixels = Pixels { width, height, levels, texels: Texels::Rgba8, filter };
        Ok(self.images(&[pixels])?.remove(0))
    }

    /// Puts pictures on the device for quads to be filled with, each a layer of a shelf
    /// (`shelf.rs`): quads whose pictures share one are one draw call. Handed over together,
    /// those of a class share a shelf made with room for them all. Fails as
    /// [`Gfx::packed`] does, for the first picture that would.
    pub fn images(&self, pictures: &[Pixels<'_>]) -> Result<Vec<Image>, GfxError> {
        for pixels in pictures {
            if pixels.texels != Texels::Rgba8 && !self.blocks().any(|had| had == pixels.texels) {
                return Err(GfxError::Unsupported { what: "a picture in blocks of this kind" });
            }
        }
        let wgpu = &self.wgpu;
        wgpu.shelves.borrow_mut().put(&wgpu.device, &wgpu.queue, pictures)
    }
    /// Puts a picture on the device with its smaller levels, for a mesh's surface seen from
    /// far off (on no shelf: a quad given it is drawn as a flat colour): `levels[0]` the whole picture, each after it half the one before (a side
    /// never below 1), every level sRGB bytes as [`Gfx::image`] takes them. With
    /// [`Filter::Linear`] it is blended between levels too. Fails as `image` does, and
    /// with [`GfxError::Graph`] for levels of the wrong number or size.
    pub fn texture(
        &self,
        width: u32,
        height: u32,
        levels: &[&[u8]],
        filter: Filter,
    ) -> Result<Image, GfxError> {
        self.packed(width, height, levels, Texels::Rgba8, filter)
    }

    /// The kinds of blocks a picture can be held in on this device, the best first: none
    /// on one that has none, where a picture is RGBA bytes.
    pub fn blocks(&self) -> impl Iterator<Item = Texels> {
        let has = self.wgpu.device.features();
        Texels::BLOCKS.into_iter().filter(move |texels| has.contains(block_feature(*texels)))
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
        let wgpu = &self.wgpu;
        let max = wgpu.device.limits().max_texture_dimension_2d;
        if width == 0 || height == 0 || width > max || height > max {
            return Err(GfxError::BadSize { width, height, max });
        }
        crate::texels::levels_fit(width, height, levels, texels)?;
        if texels != Texels::Rgba8 && !self.blocks().any(|had| had == texels) {
            return Err(GfxError::Unsupported { what: "a picture in blocks of this kind" });
        }
        let plain = shelves::plain(
            &wgpu.device,
            &wgpu.queue,
            &wgpu.image_layout,
            (width, height),
            (levels, texels),
            filter,
        );
        Ok(Image::plain_only(width, height, plain))
    }

    /// Draws a frame into the target through the frame graph: with the implicit graph,
    /// cleared to the batch's colour, then every quad in slice order. A quad names its
    /// image by position in `images`. Quads that follow each other and share an image,
    /// or have none, are one instanced draw call. Quad edges are not smoothed.
    pub fn render(&mut self, target: &Target, batch: &Batch<'_>, images: &[Image], meshes: &[Mesh]) {
        let into = View { view: target.view.clone(), window: false };
        self.wgpu.anew = false;
        self.runner.frame(&mut self.wgpu, &into, (target.width, target.height), batch, images, meshes);
    }

    /// Draws a frame into the window's current texture: see [`Gfx::render`].
    pub(crate) fn frame_into_window(
        &mut self,
        view: wgpu::TextureView,
        size: (u32, u32),
        batch: &Batch<'_>,
        images: &[Image],
        meshes: &[Mesh],
    ) {
        self.runner.frame(&mut self.wgpu, &View { view, window: true }, size, batch, images, meshes);
    }

    /// Reads the target back as tightly packed RGBA bytes, top row first: `width * height
    /// * 4` bytes with no padding between rows. Waits for the device to finish drawing.
    pub fn read(&self, target: &Target) -> Result<Vec<u8>, GfxError> {
        self.wgpu.read(&target.texture, target.width, target.height, BYTES_PER_PIXEL)
    }

    /// Reads one of the frame graph's targets back as the last frame left it, as 8-bit
    /// RGBA bytes like [`Gfx::read`], with its width and height: a 16-bit float target's
    /// colours are cut to 0 to 1 first. Fails with [`GfxError::Graph`] for a name the
    /// graph does not keep, or before a frame was drawn.
    pub fn read_target(&self, name: &str) -> Result<(u32, u32, Vec<u8>), GfxError> {
        let (target, (width, height), format) = self.runner.target(name).ok_or_else(|| GfxError::Graph {
            reason: format!(
                "there is no target `{name}` that a pass of the graph draws, or no frame was drawn yet"
            ),
        })?;
        let (texture, _) = self.wgpu.targets[target as usize].as_ref().expect("a target this device made");
        let rgba = match format {
            Format::Rgba16Float => {
                let halves = self.wgpu.read(texture, width, height, 8)?;
                halves.as_chunks::<2>().0.iter().map(|half| eight_bits(u16::from_le_bytes(*half))).collect()
            }
            _ => self.wgpu.read(texture, width, height, BYTES_PER_PIXEL)?,
        };
        Ok((width, height, rgba))
    }
}

/// A 16-bit float colour channel as a byte: 0 and below is 0, 1 and above 255.
fn eight_bits(half: u16) -> u8 {
    let (exponent, mantissa) = (i32::from((half >> 10) & 0x1f), f32::from(half & 0x3ff));
    let magnitude = match exponent {
        0 => mantissa / 1024.0 / 16384.0,
        31 => f32::INFINITY,
        _ => (1.0 + mantissa / 1024.0) * f32::powi(2.0, exponent - 15),
    };
    match half >> 15 {
        1 => 0,
        _ => (magnitude.min(1.0) * 255.0).round() as u8,
    }
}

/// A target's pixels on their way out of the device ([`Gfx::read_begin`]): the copy is
/// asked and the card does it after the drawing it was handed, while the program goes on.
#[derive(Debug)]
pub struct Reading {
    device: wgpu::Device,
    buffer: wgpu::Buffer,
    asked: wgpu::SubmissionIndex,
    mapped: mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>,
    /// Where the buffer goes back when its pixels are out.
    spare: Spare,
    /// The bytes of a row as the device pads it, as the picture has it, and the rows.
    rows: (u32, u32, u32),
}

impl Reading {
    /// The pixels, rows tightly packed, top first. Waits for the card to have drawn what
    /// it was handed before this was begun, and for nothing handed to it since.
    pub fn finish(self) -> Result<Vec<u8>, GfxError> {
        let bad = |reason: String| GfxError::Readback { reason };
        let wait = wgpu::PollType::Wait { submission_index: Some(self.asked), timeout: None };
        self.device.poll(wait).map_err(|error| bad(error.to_string()))?;
        self.mapped
            .recv()
            .map_err(|error| bad(error.to_string()))?
            .map_err(|error| bad(error.to_string()))?;
        let mapped = self.buffer.get_mapped_range(..).map_err(|error| bad(error.to_string()))?;
        let (padded, row_bytes, height) = self.rows;
        let pixels = unpad_rows(&mapped, padded as usize, row_bytes as usize, height as usize);
        drop(mapped);
        self.buffer.unmap();
        if let Ok(mut spare) = self.spare.lock() {
            if spare.len() < SPARE {
                spare.push(self.buffer);
            }
        }
        Ok(pixels)
    }
}

impl Gfx {
    /// Begins reading the target back as [`Gfx::read`] gives it, and does not wait: the
    /// pixels are those drawn so far, whatever is drawn into the target after.
    pub fn read_begin(&self, target: &Target) -> Reading {
        self.wgpu.read_begin(&target.texture, target.width, target.height, BYTES_PER_PIXEL)
    }
}

impl Wgpu {
    /// Copies a texture's pixels out, `bytes` to a pixel, rows tightly packed, top first.
    /// Waits for the device to finish drawing.
    fn read(
        &self,
        texture: &wgpu::Texture,
        width: u32,
        height: u32,
        bytes: u32,
    ) -> Result<Vec<u8>, GfxError> {
        self.read_begin(texture, width, height, bytes).finish()
    }

    /// Asks the device for a copy of a texture's pixels, `bytes` to a pixel.
    fn read_begin(&self, texture: &wgpu::Texture, width: u32, height: u32, bytes: u32) -> Reading {
        let row_bytes = width * bytes;
        let padded = padded_row_bytes(row_bytes, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let size = u64::from(padded) * u64::from(height);
        let kept = self.spare.lock().ok().and_then(|mut spare| {
            let at = spare.iter().position(|buffer| buffer.size() == size)?;
            Some(spare.swap_remove(at))
        });
        let buffer = kept.unwrap_or_else(|| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frost readback"),
                size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        });
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        let asked = self.queue.submit([encoder.finish()]);
        let (sender, mapped) = mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            // A reading let go of before it is finished has no receiver: nothing to tell.
            let _ = sender.send(result);
        });
        let (device, rows) = (self.device.clone(), (padded, row_bytes, height));
        let spare = self.spare.clone();
        Reading { device, buffer, asked, mapped, spare, rows }
    }

    /// Opens a device on an adapter, with what every pipeline shares: the shader, layouts, white pixel.
    fn open(adapter: &wgpu::Adapter, window_format: Option<wgpu::TextureFormat>) -> Result<Self, GfxError> {
        // WebGL2 offers less than the defaults ask for; everything this crate draws fits. So may a phone's
        // adapter: the iPhone simulator's Metal has 15 values between the stages where the defaults ask for
        // 16. Asking for no more than the adapter offers changes nothing on an adapter that has the defaults.
        let gl = adapter.get_info().backend == wgpu::Backend::Gl;
        let required_limits = match gl {
            // The size of a texture is the one limit the least device has too little of: 2,048
            // a side is under a laptop's screen at two pixels a point, and any phone's.
            true => wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
            false => wgpu::Limits::default().or_worse_values_from(&adapter.limits()),
        };
        // Timestamps at the edges of passes, where the adapter has them (`gfx/timing.rs`).
        // And the blocks pictures can be held in: those it has, and no more.
        let wanted =
            Texels::BLOCKS.into_iter().map(block_feature).fold(wgpu::Features::TIMESTAMP_QUERY, |a, b| a | b);
        let required_features = adapter.features() & wanted;
        let descriptor = wgpu::DeviceDescriptor {
            required_limits,
            required_features,
            ..wgpu::DeviceDescriptor::default()
        };
        let (device, queue) = block_on(adapter.request_device(&descriptor))
            .map_err(|error| GfxError::NoDevice { reason: error.to_string() })?;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("frost quad"),
            source: wgpu::ShaderSource::Wgsl(crate::QUADS.into()),
        });
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frost quad"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        #[cfg(feature = "lights2d")]
        let uniform_layout = lit::uniform_layout(&device, uniform_layout);
        let image_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frost image"),
            entries: &image_entries(),
        });
        let white = shelves::plain(
            &device,
            &queue,
            &image_layout,
            (1, 1),
            (&[&[255; 4]], Texels::Rgba8),
            Filter::Nearest,
        );
        let mut shelves = shelves::Shelves::new(&device, &white.view, (gl, &image_layout));
        let quads_layout = |shelf| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("frost quad"),
                bind_group_layouts: &[Some(&uniform_layout), Some(&shelves.backdrops), Some(shelf)],
                immediate_size: 0,
            })
        };
        // The quads' twin that mixes shelves binds a set of them (`shelf::MIXED`).
        let pipeline_layout = [quads_layout(&shelves.layout), quads_layout(&shelves.mixing)];
        let one: &[&[u8]] = &[&[255; 4]];
        let pixels =
            Pixels { width: 1, height: 1, levels: one, texels: Texels::Rgba8, filter: Filter::Nearest };
        let white_quads = shelves.put(&device, &queue, &[pixels])?.remove(0);
        let [white, _] = white.bindings.clone();
        let read = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let effect_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frost effect"),
            entries: &[
                read(0),
                read(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                read(4),
            ],
        });
        let effect_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("frost effect"),
            bind_group_layouts: &[Some(&effect_layout)],
            immediate_size: 0,
        });
        let soft = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("frost effect"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let floats = crate::probe::floats(adapter);
        Ok(Self {
            timer: None,
            gather: None,
            packed: packed::Packed::default(),
            modules: modules::Modules::default(),
            patch: None,
            culler: None,
            #[cfg(feature = "baked")]
            baked: None,
            #[cfg(feature = "baked")]
            relighter: None,
            spare: Spare::default(),
            prepass: prepass::Prepass::default(),
            indirect: indirect::Arena::new(
                adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::INDIRECT_EXECUTION),
            ),
            #[cfg(feature = "lights2d")]
            lit: lit::Lit::new(&device),
            device,
            queue,
            shader,
            uniform_layout,
            pipeline_layout,
            image_layout,
            white,
            shelves: std::cell::RefCell::new(shelves),
            white_quads,
            effect_layout,
            effect_pipeline_layout,
            soft,
            floats,
            file_samplers: false,
            anisotropy: adapter
                .get_downlevel_capabilities()
                .flags
                .contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING),
            msaa: crate::probe::msaa4(adapter),
            window_format,
            buffers: Vec::new(),
            groups: Vec::new(),
            targets: Vec::new(),
            meshes: None,
            pipelines: later::Later::default(),
            owned: crate::stage::Owned::default(),
            encoder: None,
            drawn: std::collections::HashSet::new(),
            anew: false,
            built: 0,
        })
    }
    /// The module of effect `name`, the engine's or one of the game's `effects`. One the
    /// device refuses is said of the game's own file and line.
    fn effect_module(
        &mut self,
        effects: &[EffectSpec],
        name: &str,
        float: bool,
        whole: bool,
    ) -> Result<wgpu::ShaderModule, GfxError> {
        let Some(wgsl) = crate::stage::effect_module(effects, name, float, whole) else {
            return Err(GfxError::Graph { reason: format!("there is no effect `{name}`") });
        };
        self.module("frost effect", wgsl)
            .map_err(|error| GfxError::Graph { reason: crate::stage::effect_refused(effects, name, &error) })
    }
    /// The layout of an effect's pipeline: its targets and numbers as group 0, and with
    /// `pictured` its own pictures as group 1, in a material's pictures' layout.
    fn effect_layout_for(&mut self, pictured: bool) -> wgpu::PipelineLayout {
        if !pictured {
            return self.effect_pipeline_layout.clone();
        }
        let material = self.mesh_parts().material.layout.clone();
        self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("frost effect with pictures"),
            bind_group_layouts: &[Some(&self.effect_layout), Some(&material)],
            immediate_size: 0,
        })
    }
    /// The pipeline of an effect from its module, for one format.
    fn effect_pipeline(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        module: &wgpu::ShaderModule,
        format: wgpu::TextureFormat,
        over: bool,
    ) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("frost effect"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("cover"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("run"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                // An effect writes every pixel of its target whole; a ring is laid over it.
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: over.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// The quad pipeline for one format: `asked` as `batch::quads_kind` gives it.
    fn quads(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        shader: &wgpu::ShaderModule,
        format: wgpu::TextureFormat,
        asked: u32,
    ) -> wgpu::RenderPipeline {
        // Below 16, which; above, how it meets a mask's stencil (`masks.rs`).
        #[cfg(feature = "masks")]
        let (which, stencil) = (asked & 15, asked >> 4);
        #[cfg(not(feature = "masks"))]
        let which = asked;
        let [quad, shape] = QUAD_BUFFERS.map(Some);
        // A cut writes the stencil alone (`masks.rs`), in a program that has masks.
        #[cfg(feature = "masks")]
        let cuts = stencil >= 2;
        #[cfg(not(feature = "masks"))]
        let cuts = false;
        let (vertex, fragment, buffers) = match which {
            1 => ("shape_vertex", "shape_fragment", &[quad, shape][..]),
            #[cfg(all(feature = "pixel", feature = "masks"))]
            2 if cuts => ("pixel_vertex", "pixel_mask_fragment", &[quad][..]),
            #[cfg(feature = "pixel")]
            2 => ("pixel_vertex", "pixel_fragment", &[quad][..]),
            #[cfg(feature = "masks")]
            _ if cuts => ("vertex", "mask_fragment", &[quad][..]),
            3 => ("vertex", "mixed_fragment", &[quad][..]),
            _ => ("vertex", "fragment", &[quad][..]),
        };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("frost quad"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some(vertex),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..wgpu::PrimitiveState::default()
            },
            #[cfg(feature = "masks")]
            depth_stencil: crate::masks::state(stencil),
            #[cfg(not(feature = "masks"))]
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(fragment),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    // The shader multiplies colour by alpha: see quad.wgsl.
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: if cuts { wgpu::ColorWrites::empty() } else { wgpu::ColorWrites::ALL },
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

/// The quads' two buffers: a quad's instance, and beside it its entry of the shapes' buffer
/// (`batch::pack_shapes`): a shape's own numbers (kind, width, from, to; dash, two more and a
/// clip's radius; corners; three colours; the clip; a box's fill beyond its colours), or a
/// material's numbers and the clock (`sprite.wgsl`).
pub(crate) const QUAD_BUFFERS: [wgpu::VertexBufferLayout<'static>; 2] = [
    wgpu::VertexBufferLayout {
        array_stride: INSTANCE_BYTES as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x2,
            1 => Float32x2,
            2 => Float32,
            3 => Uint8x4,
            4 => Float32x4,
            5 => Float32,
            14 => Uint32,
        ],
    },
    wgpu::VertexBufferLayout {
        array_stride: SHAPE_BYTES as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![
            6 => Float32x4,
            7 => Float32x4,
            8 => Float32x4,
            9 => Uint8x4,
            10 => Uint8x4,
            11 => Uint8x4,
            12 => Float32x4,
            13 => Float32x4,
        ],
    },
];

/// Puts `item` in the first free place of `table`, and returns that place.
pub(crate) fn put<T>(table: &mut Vec<Option<T>>, item: T) -> u32 {
    match table.iter().position(Option::is_none) {
        Some(at) => {
            table[at] = Some(item);
            at as u32
        }
        None => {
            table.push(Some(item));
            table.len() as u32 - 1
        }
    }
}

/// The texture format a target of the graph is made in.
pub(crate) fn texture_format(format: Format) -> wgpu::TextureFormat {
    match format {
        Format::Rgba8 => FORMAT,
        Format::Rgba16Float => wgpu::TextureFormat::Rgba16Float,
        Format::Depth => wgpu::TextureFormat::Depth32Float,
        #[cfg(feature = "masks")]
        Format::Stencil => wgpu::TextureFormat::Depth24PlusStencil8,
    }
}

/// The texture format a picture's texels are put on the device in.
fn picture_format(texels: Texels) -> wgpu::TextureFormat {
    match texels {
        Texels::Rgba8 => FORMAT,
        Texels::Astc => {
            wgpu::TextureFormat::Astc { block: wgpu::AstcBlock::B4x4, channel: wgpu::AstcChannel::Unorm }
        }
        Texels::Bc7 => wgpu::TextureFormat::Bc7RgbaUnorm,
        Texels::Etc2 => wgpu::TextureFormat::Etc2Rgba8Unorm,
    }
}

/// What a device must have for a picture in these texels.
fn block_feature(texels: Texels) -> wgpu::Features {
    picture_format(texels).required_features()
}

/// Runs a future to completion on this thread. The native backends finish adapter and
/// device requests on the first poll, so this is not a general executor.
pub(crate) fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        std::thread::yield_now();
    }
}

/// The image group: a picture and its sampler, which a quad's picture and a spot's cookie
/// are bound through.
pub(crate) fn image_entries() -> [wgpu::BindGroupLayoutEntry; 2] {
    [
        wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
    ]
}

pub(crate) mod slots;
#[cfg(test)]
mod tests;

mod held;
mod pass;
mod shelves;
mod timing;
pub(crate) use held::{texture_bytes, Held};

mod copy;
mod indirect;
mod pipeline;
mod prepass;

mod cull;
mod device;
mod gather;
mod later;
mod modules;
mod packed;
mod patch;
mod pour;
pub use pour::Pouring;

// Last, so a player that never asks keeps every line above where it was.
#[cfg(feature = "timings")]
impl Gfx {
    /// The graphics interface the device draws through, by its everyday name: `Metal`,
    /// `Vulkan`, `Direct3D 12`, `GL` (`WebGL2` in a browser). What a build's timings name.
    pub fn backend(&self) -> &'static str {
        match self.wgpu.device.adapter_info().backend {
            wgpu::Backend::Metal => "Metal",
            wgpu::Backend::Vulkan => "Vulkan",
            wgpu::Backend::Dx12 => "Direct3D 12",
            wgpu::Backend::Gl if cfg!(target_family = "wasm") => "WebGL2",
            wgpu::Backend::Gl => "GL",
            wgpu::Backend::BrowserWebGpu => "WebGPU",
            wgpu::Backend::Noop => "none",
        }
    }
}

#[cfg(feature = "lights2d")]
mod lit;
#[cfg(feature = "normals2d")]
mod normals;

// Baked light (`gfx/baked.rs`), in a program with it.
#[cfg(feature = "baked")]
pub(crate) mod baked;
#[cfg(feature = "baked")]
mod relight;

// A material's sprites (`sprite.wgsl`), last.
mod sprite;
