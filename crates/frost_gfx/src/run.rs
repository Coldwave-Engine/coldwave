//! Runs a compiled frame graph on a device. This is the code above the seam: written
//! once, for both backends. Below the seam each backend implements [`Device`], a handful
//! of calls that make things on the device and draw a pass from a list of commands, and
//! nothing about quads, layers, targets or passes is written twice.
//!
//! The targets a graph declares are made when the first frame is drawn and again when
//! the size drawn into changes; pipelines only ever when the graph is made ready.

use crate::batch::{
    pack, pack_shapes, Batch, View3, INSTANCE_BYTES, MESH_INSTANCE_BYTES, SHAPE_BYTES, VIEW_BYTES,
};
#[cfg(test)]
use crate::batch::{MeshDraw, Quad};
use crate::error::GfxError;
use crate::graph::{Compiled, Format, PipelineKind, Work};
#[cfg(test)]
use crate::graph::{EffectSpec, MaterialSpec};
use crate::raster::Mode;
use draws::{draw_meshes, draw_quads, Bound, Drawn};

/// Quads the instance buffer holds before it first grows.
pub(crate) const FIRST_CAPACITY: u64 = 256;

/// What a device buffer is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BufferUse {
    /// Per-instance vertex data, written each frame.
    Instances,
    /// Persistent mesh records, also read by compute on devices that support it.
    MeshInstances,
    /// A small uniform block.
    Uniform,
}

mod command;
pub(crate) use command::{tally, Command, Dest, Things};

mod device;
pub(crate) use device::Device;

/// A declared target as it is on the device now, and each effect pass's bind group: made
/// for one size of frame.
#[derive(Debug, Default)]
struct Made {
    /// The size they were made for, and the scale ([`crate::Gfx::set_scale`]).
    size: (u32, u32),
    scale: f32,
    window: bool,
    multisample: Vec<Option<u32>>,
    /// The device's number for each of the graph's texture slots, and its size.
    slots: Vec<u32>,
    sizes: Vec<(u32, u32)>,
    /// Each step's effect bind group and uniform buffer, for the steps that run one, and
    /// the size of what it writes.
    effects: Vec<Option<(u32, u32)>>,
    written: Vec<(u32, u32)>,
    /// Each pass of layers' backdrop bound as a picture, for the passes that read one.
    pictures: Vec<Option<u32>>,
    /// What `taa` kept of the frames before (`run/steady.rs`), in a graph with one.
    steady: Option<steady::Kept>,
}

/// What a graph that draws meshes keeps on the device besides.
#[derive(Debug)]
pub(crate) struct Meshes {
    /// Held only by a program that draws 3D ([`crate::Three`]).
    _three: crate::Three,
    pub(crate) view: u32,
    pub(crate) group: u32,
    instances: u32,
    capacity: u64,
    source: u32,
    kept: instances::Instances,
    /// Sun then spot, each made only when first requested.
    pub(crate) shadows: [Option<Shadows>; 2],
    /// The shadow atlas of the other lights that cast shadows, made when first requested.
    pub(crate) atlas: Option<Atlas>,
    /// The view bound with maps or ambient occlusion, and which: the sun's map, the
    /// spot's, the atlas and the occlusion's target. Made again when one is another.
    pub(crate) lit: Option<(u32, [Option<u32>; 5])>,
    /// A flat mirror's view, when the graph has one (`run/mirror.rs`).
    #[cfg(feature = "mirror")]
    pub(crate) mirror: Option<mirror::Glass>,
    /// The frame's picture of the sky's data and the joints (`skin.rs`), and its rows.
    pub(crate) joints: (u32, u32),
    /// The physical sky the frame's picture holds, while the frame has one.
    pub(crate) sky: Option<std::sync::Arc<crate::SkyData>>,
    pub(crate) held: views::Held,
    /// Whether the view's buffer holds the tail of the lights past the strongest
    /// (`grid.rs`): made so when a frame first has them, never before.
    #[cfg(feature = "3d")]
    pub(crate) grown: bool,
    /// That tail's bytes, written in each frame that has it.
    #[cfg(feature = "3d")]
    tail: Vec<u8>,
    /// The baked light every view group binds, while the frame has it.
    #[cfg(feature = "baked")]
    pub(crate) baked: Option<std::sync::Arc<crate::Baked>>,
    /// Whether the game has baked light: what its view groups' layout is.
    #[cfg(feature = "baked")]
    pub(crate) bakes: bool,
}

/// One map, its cast group, a separate uniform buffer for a spot, and material pipelines;
/// for the sun's cascades past the nearest, a uniform buffer and cast group each.
#[derive(Debug)]
pub(crate) struct Shadows {
    map: u32,
    buffer: Option<u32>,
    cast: u32,
    pipelines: Vec<u32>,
    cascades: Vec<(u32, u32)>,
}

/// The shadow atlas: one depth target of [`crate::ATLAS_SIDE`] square, and for each face
/// drawn so far a uniform buffer holding the view with that face's matrix as its shadow,
/// and the cast group over it; the material pipelines the casters are drawn with.
#[derive(Debug)]
pub(crate) struct Atlas {
    map: u32,
    faces: Vec<(u32, u32)>,
    pipelines: Vec<u32>,
}

/// A compiled graph made ready on a device: its pipelines, and the buffers a frame
/// writes. What a frame is drawn by on either backend.
#[derive(Debug)]
pub(crate) struct Runner {
    pub(crate) graph: Compiled,
    /// Only an explicitly requested ACES presentation enables linear float drawing.
    tonemap: bool,
    /// The device's number for each of the graph's pipelines.
    pipelines: Vec<u32>,
    variants: Vec<(u32, [u32; 6])>,
    /// Whether the variants that cut a masked part by its cutoff were made (`run/masks.rs`).
    masked: bool,
    /// Every mesh pipeline's skinned variant, made when a posed mesh is first drawn.
    pub(crate) skinned: crate::skin::Skinned,
    /// Every lit pipeline's twin for a physical sky, made when a frame first has one.
    physical: crate::physical::Physical,
    /// Every lit pipeline's many-lights twin, made when a frame first has more lights than
    /// the strongest (`many.rs`).
    #[cfg(feature = "3d")]
    many: crate::many::Many,
    /// Every lit pipeline's twin that writes no depth, made when a see-through thing is first drawn.
    over: crate::over::Over,
    /// Every lit pipeline's outline twins, made when a thing is first outlined.
    outlines: crate::outlines::Outlines,
    /// The variants the game can draw with, made as it loads (`run/warm.rs`).
    warm: warm::Kept,
    /// The pipeline the bars are drawn with: the quads into `frame`.
    bars: usize,
    /// For each pipeline of quads, the device's numbers for the shapes' and the pixel
    /// pipeline of the same format.
    shapes_of: Vec<draws::Beside>,
    /// What a frame's masks made: a stencil, and pipelines that meet it (`run/stencil.rs`).
    #[cfg(feature = "masks")]
    masking: stencil::Masking,
    /// For each plain pipeline of meshes, the device's numbers for it and for each
    /// material's beside it, by material number.
    materials_of: Vec<Vec<u32>>,
    /// The specks' pipeline beside each plain meshes pipeline, by pipeline number.
    specks_of: Vec<Option<u32>>,
    /// The shapes' buffer and the quads it has room for.
    shapes: u32,
    shapes_capacity: u64,
    camera: u32,
    uniforms: u32,
    instances: u32,
    /// Quads `instances` has room for.
    capacity: u64,
    /// The steps a frame leaves out, by step: a glass blur's below its reach (`glass.rs`).
    unread: Vec<bool>,
    /// What `instances`, `shapes` and `camera` were last sent: a frame sends what changed.
    sent: [sent::Sent; 3],
    made: Made,
    /// How much smaller than the frame its frame-sized targets are: `scaled.rs`.
    pub(crate) scale: f32,
    /// For a graph with a meshes or a sky pass: the view's buffer and bind group, and the placed
    /// meshes' instance buffer with the room it has.
    meshes: Option<Meshes>,
    /// Packed instance bytes, runs of one image and a pass's commands, kept between
    /// frames so a frame does not allocate.
    scratch: Vec<u8>,
    /// This frame's pictures as its quads see them.
    seen: crate::shelf::Seen,
    runs: Vec<[u32; 2]>,
    commands: Vec<Command>,
    /// The draws each step made in the last frame drawn; empty before one.
    drawn: Vec<u32>,
    /// The milliseconds each step took on the CPU in the last frame drawn: recording its
    /// commands and handing them to the device. A measurement, never part of a picture.
    took: Vec<f64>,
    /// What the outline passes keep (`run/rings.rs`), and a window's pixels to a point.
    rings: rings::Rings,
    pub(crate) points: f32,
}

impl Runner {
    /// The device's number for the sun's shadow map, once a frame has cast shadows. Read
    /// only by `Gfx::shadow_map` (`lit/read.rs`), which the `wgpu` backend alone has.
    #[cfg(feature = "wgpu")]
    pub(crate) fn shadow_map(&self) -> Option<u32> {
        self.meshes.as_ref()?.shadows[0].as_ref().map(|shadows| shadows.map)
    }

    /// Makes ready what `graph` needs on `device`: every pipeline, the camera's uniforms
    /// and the instance buffer.
    pub(crate) fn new<D: Device + ?Sized>(device: &mut D, graph: Compiled) -> Result<Self, GfxError> {
        let effect = |named: &str| {
            graph.steps.iter().any(|step| matches!(&step.work, Work::Effect { name, .. } if name == named))
        };
        let (tonemap, steadied) = (effect("aces"), effect(crate::steady::TAA));
        device.samplers(graph.raster.samplers);
        let mode = |kind: &PipelineKind| Mode {
            #[cfg(not(feature = "mirror"))]
            samples: if matches!(
                kind,
                PipelineKind::Meshes(..) | PipelineKind::Specks(..) | PipelineKind::Sky(..)
            ) {
                graph.raster.samples
            } else {
                1
            },
            // A flat mirror's pass has one sample, whatever the frame's.
            #[cfg(feature = "mirror")]
            samples: match kind {
                PipelineKind::Meshes(.., lit) if lit.mirrored => 1,
                PipelineKind::Meshes(..) | PipelineKind::Specks(..) | PipelineKind::Sky(..) => {
                    graph.raster.samples
                }
                _ => 1,
            },
            hdr: tonemap && kind.format() == Format::Rgba16Float,
            #[cfg(feature = "baked")]
            baked: graph.raster.baked,
            ..steady::mode(steadied, kind, &graph.materials)
        };
        let pipelines: Vec<u32> = graph
            .pipelines
            .iter()
            .map(|kind| device.pipeline(kind, &graph.materials, &graph.effects, mode(kind)))
            .collect::<Result<_, _>>()?;
        let mut skinned = crate::skin::Skinned::default();
        graph.pipelines.iter().zip(&pipelines).for_each(|(kind, id)| skinned.note(kind, *id, mode(kind)));
        let mut variants = Vec::new();
        if graph.raster.cull || graph.raster.samples > 1 {
            for (kind, &base) in graph.pipelines.iter().zip(&pipelines) {
                // A distance pass culls as the lit one does, and is single-sampled.
                let distance = matches!(kind, PipelineKind::Distance(..));
                if !matches!(kind, PipelineKind::Meshes(..)) && !distance {
                    continue;
                }
                let mut choices = [base; 6];
                for (at, choice) in choices.iter_mut().enumerate().skip(1) {
                    let faces = at as u32 % 3;
                    let coverage = at >= 3;
                    #[cfg(not(feature = "mirror"))]
                    if (faces != 0 && !graph.raster.cull)
                        || (coverage && (graph.raster.samples == 1 || distance))
                    {
                        continue;
                    }
                    // A mirror's pass has one sample.
                    #[cfg(feature = "mirror")]
                    if (faces != 0 && !graph.raster.cull)
                        || (coverage && (mode(kind).samples == 1 || distance))
                    {
                        continue;
                    }
                    let chosen = Mode { faces, coverage, ..mode(kind) };
                    *choice = device.pipeline(kind, &graph.materials, &graph.effects, chosen)?;
                    skinned.note(kind, *choice, chosen);
                }
                variants.push((base, choices));
            }
        }
        let bars = graph
            .pipelines
            .iter()
            .position(|kind| *kind == PipelineKind::Quads(Format::Rgba8))
            .expect("a compiled graph has the quads into the frame");
        let shapes_of = draws::beside(&graph.pipelines, &pipelines);
        let beside = |grounds: &[u32], kind: &dyn Fn(u32) -> PipelineKind| -> Vec<u32> {
            (0..=graph.materials.len() as u32)
                .chain(grounds.iter().copied())
                .filter_map(|material| {
                    let kind = kind(material);
                    graph.pipelines.iter().position(|other| *other == kind).map(|at| pipelines[at])
                })
                .collect()
        };
        let materials_of = graph
            .pipelines
            .iter()
            .map(|kind| match *kind {
                PipelineKind::Meshes(format, depth, 0, shaded) => {
                    beside(&[crate::stage::GROUND, crate::stage::GROUND_PLAIN], &|material| {
                        // One with pictures of its own reads no reflections.
                        #[cfg(feature = "mirror")]
                        let shaded = shaded.of(material, &graph.materials);
                        PipelineKind::Meshes(format, depth, material, shaded)
                    })
                }
                PipelineKind::Distance(format, depth, 0) => beside(&[crate::stage::GROUND], &|material| {
                    PipelineKind::Distance(format, depth, material)
                }),
                // A material's sprites beside each pipeline of quads, by material number.
                PipelineKind::Quads(format) => {
                    beside(&[], &|material| PipelineKind::Sprite(format, material))
                }
                _ => Vec::new(),
            })
            .collect();
        // Each meshes pipeline's specks' pipeline, for its format and depth.
        let specks_of = graph
            .pipelines
            .iter()
            .map(|kind| match *kind {
                PipelineKind::Meshes(format, depth, 0, _) => graph
                    .pipelines
                    .iter()
                    .position(|other| *other == PipelineKind::Specks(format, depth))
                    .map(|at| pipelines[at]),
                _ => None,
            })
            .collect();
        let camera = device.buffer(16, BufferUse::Uniform);
        let uniforms = device.uniforms(camera);
        let instances = device.buffer(FIRST_CAPACITY * INSTANCE_BYTES as u64, BufferUse::Instances);
        let shapes = device.buffer(FIRST_CAPACITY * SHAPE_BYTES as u64, BufferUse::Instances);
        // The sky is drawn as the meshes' view sees it, so a graph with either has the view.
        let viewed =
            graph.steps.iter().any(|step| matches!(step.work, Work::Meshes | Work::Sky | Work::Distance));
        // Only in a program that draws 3D: one without refuses such a graph as the game
        // loads, and has none of what draws it ([`crate::Three`]).
        let meshes = crate::Three::new().filter(|_| viewed).map(|three| {
            let view = device.buffer(VIEW_BYTES, BufferUse::Uniform);
            let joints = (device.joints(1), 1);
            #[cfg(feature = "baked")]
            let bakes = graph.raster.baked;
            let read = Read {
                #[cfg(feature = "baked")]
                bakes,
                ..Read::default()
            };
            let group = device.view(view, None, None, None, [None; 2], joints.0, read);
            let instances =
                device.buffer(FIRST_CAPACITY * MESH_INSTANCE_BYTES as u64, BufferUse::MeshInstances);
            let (shadows, atlas, lit) = ([None, None], None, None);
            let sky = None;
            Meshes {
                _three: three,
                view,
                group,
                instances,
                capacity: FIRST_CAPACITY,
                source: device.buffer(FIRST_CAPACITY * MESH_INSTANCE_BYTES as u64, BufferUse::MeshInstances),
                kept: instances::Instances::default(),
                shadows,
                atlas,
                lit,
                #[cfg(feature = "mirror")]
                mirror: mirror::Glass::of(device, &graph, joints.0),
                joints,
                sky,
                held: views::Held::default(),
                #[cfg(feature = "3d")]
                grown: false,
                #[cfg(feature = "3d")]
                tail: Vec::new(),
                #[cfg(feature = "baked")]
                baked: None,
                #[cfg(feature = "baked")]
                bakes,
            }
        });
        Ok(Self {
            tonemap,
            meshes,
            shapes_of,
            #[cfg(feature = "masks")]
            masking: Default::default(),
            materials_of,
            specks_of,
            shapes,
            shapes_capacity: FIRST_CAPACITY,
            graph,
            pipelines,
            variants,
            skinned,
            masked: false,
            physical: Default::default(),
            #[cfg(feature = "3d")]
            many: Default::default(),
            over: Default::default(),
            outlines: Default::default(),
            warm: Default::default(),
            bars,
            camera,
            uniforms,
            instances,
            capacity: FIRST_CAPACITY,
            sent: Default::default(),
            unread: Vec::new(),
            made: Made::default(),
            scale: 1.0,
            scratch: Vec::new(),
            seen: Default::default(),
            runs: Vec::new(),
            commands: Vec::new(),
            drawn: Vec::new(),
            took: Vec::new(),
            rings: Default::default(),
            points: 1.0,
        })
    }

    /// Lets go of everything the runner made on `device`, before another graph is made
    /// ready there.
    pub(crate) fn free<D: Device + ?Sized>(mut self, device: &mut D) {
        self.unmake(device);
        self.rings.free(device);
        #[cfg(feature = "masks")]
        self.masking.free(device);
        device.free_buffer(self.instances);
        device.free_buffer(self.shapes);
        device.free_buffer(self.camera);
        device.free_group(self.uniforms);
        if let Some(mut meshes) = self.meshes {
            meshes.free_held(device);
            device.free_buffer(meshes.view);
            device.free_buffer(meshes.instances);
            device.free_buffer(meshes.source);
            device.free_group(meshes.group);
            device.free_target(meshes.joints.0);
            if let Some((lit, _)) = meshes.lit {
                device.free_group(lit);
            }
            #[cfg(feature = "mirror")]
            meshes.mirror.into_iter().for_each(|glass| glass.free(device));
            for shadows in meshes.shadows.into_iter().flatten() {
                if let Some(buffer) = shadows.buffer {
                    device.free_buffer(buffer);
                }
                device.free_group(shadows.cast);
                device.free_target(shadows.map);
            }
            if let Some(atlas) = meshes.atlas {
                for (buffer, cast) in atlas.faces {
                    device.free_group(cast);
                    device.free_buffer(buffer);
                }
                device.free_target(atlas.map);
            }
        }
    }

    /// Draws a frame `size` pixels into `into`: every pass of the graph, in order, then one submit.
    pub(crate) fn frame<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        into: &D::View,
        size: (u32, u32),
        batch: &Batch<'_>,
        images: &[D::Image],
        meshes: &[D::Mesh],
    ) {
        let _span = frost_profile::span("gpu.submit");
        #[cfg(feature = "lights2d")]
        crate::lit2d::write(device, batch, size);
        let quads = batch.quads;
        frost_profile::count("quads", quads.len() as u64);
        // The masks' quads after the batch's, in a program that cuts them.
        #[cfg(feature = "masks")]
        let count = (quads.len() + batch.masks.quads.len()) as u64;
        #[cfg(not(feature = "masks"))]
        let count = quads.len() as u64;
        if count > self.capacity {
            self.capacity = count.next_power_of_two();
            device.free_buffer(self.instances);
            self.instances = device.buffer(self.capacity * INSTANCE_BYTES as u64, BufferUse::Instances);
            self.sent[0].forget();
        }
        if ((self.made.size, self.made.scale) != (size, self.scale) || self.made.window != D::window(into))
            && (!self.graph.slots.is_empty() || self.graph.raster.samples > 1)
        {
            self.make(device, size, D::window(into));
        }
        // A pixel of the frame in the camera's units: what a box's quad is grown by.
        let camera = batch.camera;
        let across = (camera.right - camera.left).abs() / size.0.max(1) as f32;
        let margin = across.max((camera.top - camera.bottom).abs() / size.1.max(1) as f32);
        self.seen.see(images.iter().map(D::placed));
        pack(quads, margin, &self.seen.words, &mut self.scratch);
        #[cfg(feature = "masks")]
        crate::masks::pack(&batch.masks, &self.seen.words, &mut self.scratch);
        // What goes to the device for this frame, and the room the buffer has.
        frost_profile::count("instance_bytes", count * INSTANCE_BYTES as u64);
        frost_profile::count("instance_buffer_bytes", self.capacity * INSTANCE_BYTES as u64);
        self.sent[0].write(device, self.instances, &self.scratch);
        // The quads drawn over a backdrop, where a box of glass shows it.
        let glassed = self.graph.steps.iter().find_map(|step| match step.work {
            Work::Layers { from, to } if !step.read.is_empty() => Some(batch.layers_of(from, to)),
            _ => None,
        });
        let glassed = glassed.map_or(0..0, |(start, end)| start..end);
        // The blur's passes below its reach, or all of it with no glass drawn: left out.
        let drawn = quads[glassed.clone()].iter().any(crate::batch::glassy);
        crate::glass::unread(&self.graph.steps, batch.tuned, drawn, &mut self.unread);
        let materials = (batch.numbers, batch.view.clock);
        let shaped = pack_shapes(
            quads,
            batch.clips,
            (&self.seen.firsts, margin, glassed),
            materials,
            &mut self.scratch,
        );
        if shaped {
            if count > self.shapes_capacity {
                self.shapes_capacity = count.next_power_of_two();
                device.free_buffer(self.shapes);
                self.shapes = device.buffer(self.shapes_capacity * SHAPE_BYTES as u64, BufferUse::Instances);
                self.sent[1].forget();
            }
            frost_profile::work("shape_bytes", self.scratch.len() as u64);
            self.sent[1].write(device, self.shapes, &self.scratch);
        }
        self.sent[2].write(device, self.camera, &batch.camera.uniform());
        // The materials' and effects' own pictures, which a pipeline that reads them binds.
        device.own_pictures(&batch.view.pictures);
        let clear = batch.clear;
        let clear = [clear.r, clear.g, clear.b, clear.a].map(|c| f64::from(c) / 255.0);
        if let Some(placed) = &mut self.meshes {
            placed.follow_sky(device, &batch.view, &mut self.scratch);
            let count = batch.meshes.len() as u64;
            placed.upload_instances(device, batch, &self.graph, &mut self.scratch);
            // The pixels a unit spans at a unit ahead, from the height drawn into.
            let mut view = batch.view.clone();
            view.pixels = size.1 as f32 * self.scale * view.clip[5].abs() / 2.0;
            // And the pixels to a unit of the frame: 1 in a picture of the frame's size, and
            // for a view that says no height.
            let units = Some(view.frame_pixel[3]).filter(|units| *units > 0.0);
            view.frame_pixel[3] = units.map_or(1.0, |units| size.1 as f32 * self.scale / units);
            if let Some(kept) = self.made.steady.as_mut() {
                kept.jitter(&mut view);
            }
            #[cfg(feature = "mirror")]
            placed.mirror_view(device, &self.graph, &mut view);
            // The lights past the strongest, after the view's own block, in a frame that has them.
            #[cfg(feature = "3d")]
            let many = placed.tail_of(device, &view);
            device.write(placed.view, &view.uniform());
            #[cfg(feature = "3d")]
            if many {
                device.write_at(placed.view, VIEW_BYTES, &placed.tail);
            }
            placed.write_held(device, batch, &view, &mut self.scratch);
            frost_profile::count("meshes", count);
            placed.joints_for(device, batch.joints, &mut self.scratch);
        }
        // The sun's shadow map, drawn before any pass when the sun casts shadows: what it
        // costs is counted with the first pass that draws meshes.
        let started = std::time::Instant::now();
        let any = self.meshes.as_ref().map_or_else(Default::default, |placed| placed.kept.survey.any);
        let physical = batch.view.atmosphere.is_some();
        #[cfg(feature = "3d")]
        let many = self.meshes.is_some() && !batch.view.more.is_empty();
        // The variants of the lit pipelines it draws with (`run/warm.rs`).
        self.ready_variants(
            device,
            meshes,
            any,
            physical,
            #[cfg(feature = "3d")]
            many,
        );
        let sun = self.shadows(device, batch, meshes, 0);
        let spot = self.shadows(device, batch, meshes, 1);
        let atlas = self.atlas(device, batch, meshes);
        let mut shadow_cost =
            Some((sun.unwrap_or(0) + spot.unwrap_or(0) + atlas.unwrap_or(0), started.elapsed()));
        let cast = sun.is_some() || spot.is_some() || atlas.is_some();

        let mut calls = 0;
        let frame = Bound {
            uniforms: self.uniforms,
            instances: self.instances,
            shapes: shaped.then_some((self.shapes, count * SHAPE_BYTES as u64)),
            clips: batch.clips,
            camera: batch.camera,
            size,
            backdrop: None,
            sprites: &[],
            #[cfg(feature = "masks")]
            cutting: None,
        };
        self.drawn.clear();
        self.took.clear();
        for (at, step) in self.graph.steps.iter().enumerate() {
            let backdrop = self.made.pictures.get(at).copied().flatten();
            let bound =
                Bound { size: step.into.map_or(size, |slot| self.made.sizes[slot]), backdrop, ..frame };
            if self.unread.get(at) == Some(&true) {
                self.drawn.push(0);
                self.took.push(0.0);
                continue;
            }
            let started = std::time::Instant::now();
            let before = calls;
            self.commands.clear();
            let pipeline = self.pipelines[step.pipeline];
            let hdr = self.tonemap && self.graph.pipelines[step.pipeline].format() == Format::Rgba16Float;
            let multisampled = self.graph.raster.samples > 1 && matches!(step.work, Work::Meshes | Work::Sky);
            // A pass of layers with a run in a mask draws with a stencil (`run/stencil.rs`).
            #[cfg_attr(not(feature = "masks"), allow(unused_mut))]
            let mut stencil = None;
            match step.work {
                Work::Layers { from, to } => {
                    let (start, end) = batch.layers_of(from, to);
                    let pipes = (pipeline, self.shapes_of[step.pipeline]);
                    let bound = Bound { sprites: &self.materials_of[step.pipeline], ..bound };
                    #[cfg(feature = "masks")]
                    let at = (step.pipeline, self.graph.pipelines[step.pipeline].format(), pipes);
                    #[cfg(feature = "masks")]
                    let (bound, pipes) = self.masking.stencilled(
                        device,
                        (bound, &batch.masks),
                        at,
                        (start..end, quads.len() as u32),
                        &mut stencil,
                    );
                    // A pass with a stencil draws a material's quads as plain ones.
                    #[cfg(feature = "masks")]
                    let bound =
                        Bound { sprites: if stencil.is_some() { &[] } else { bound.sprites }, ..bound };
                    // The last pass into the frame draws the bars after its own quads, in
                    // one run when they follow on.
                    let bars = step.bars.then_some(batch.over as usize..quads.len());
                    let (end, bars) = match bars {
                        Some(bars) if bars.start == end => (bars.end, None),
                        bars => (end, bars),
                    };
                    calls += draw_quads(
                        &mut self.commands,
                        &mut self.runs,
                        &bound,
                        &self.seen,
                        quads,
                        start..end,
                        pipes,
                    );
                    if let Some(bars) = bars {
                        calls += draw_quads(
                            &mut self.commands,
                            &mut self.runs,
                            &bound,
                            &self.seen,
                            quads,
                            bars,
                            pipes,
                        );
                    }
                }
                Work::Meshes => {
                    #[cfg(feature = "mirror")]
                    let ssr = self.graph.raster.ssr;
                    #[cfg(not(feature = "mirror"))]
                    let ssr = false;
                    let read = views::lit_reads(step, &self.made, ssr, &mut self.commands);
                    let placed = self.meshes.as_mut().expect("made for a graph with a meshes pass");
                    placed.select(device, batch, 16, batch.view.clip, self.graph.raster.cull);
                    let group = placed.bound(device, cast, read);
                    self.commands.push(Command::Cookie(
                        batch.view.cookie.filter(|&at| (at as usize) < images.len()).map_or(0, |at| at + 1),
                    ));
                    if let Some((shadow_calls, _)) = shadow_cost {
                        calls += shadow_calls;
                    }
                    let draws = placed.kept.draws(batch);
                    let specks = (batch.specks as usize).min(draws.len());
                    let all = draws.len();
                    if all > 0 {
                        let bytes = all as u64 * MESH_INSTANCE_BYTES as u64;
                        self.commands.push(Command::MeshInstances(placed.instances, bytes));
                    }
                    let with = Drawn {
                        by_material: &self.materials_of[step.pipeline],
                        grounds: 2,
                        pipeline,
                        variants: &self.variants,
                        skinned: &self.skinned,
                        physical: physical.then_some(&self.physical),
                        over: &self.over,
                        outlines: Some(&self.outlines),
                        #[cfg(feature = "3d")]
                        many: many.then_some(&self.many),
                        cull: self.graph.raster.cull,
                        masks: true,
                    };
                    calls += draw_meshes::<D>(
                        &mut self.commands,
                        (&draws[..all - specks], placed.kept.opaque()),
                        &placed.kept.runs.ranges,
                        &with,
                        group,
                        meshes,
                    );
                    // The specks last: added over everything else, from where they are in
                    // the one buffer of this frame's meshes.
                    if let (Some(adding), true) = (self.specks_of[step.pipeline], specks > 0) {
                        self.commands.push(Command::Pipeline(adding));
                        self.commands.push(Command::View(group));
                        let mut first = all - specks;
                        while first < all {
                            let mesh = draws[first].mesh;
                            let run = draws[first..].iter().take(placed.kept.speck_run());
                            let count = run.take_while(|draw| draw.mesh == mesh).count();
                            if (mesh as usize) < meshes.len() {
                                self.commands.push(Command::Mesh {
                                    mesh,
                                    first: first as u32,
                                    count: count as u32,
                                    tile: None,
                                    opaque: false,
                                    outline: false,
                                });
                                calls += 1;
                            }
                            first += count;
                        }
                    }
                    // Over a depth target, the depth is taken back to the farthest first.
                    let lit = Mode { samples: self.graph.raster.samples, ..Mode::default() };
                    let reset = step.depth.map(|_| (&self.graph.pipelines[step.pipeline], lit));
                    calls += placed.hold(device, batch, (cast, reset), (&mut self.commands, &with, meshes));
                    if step.bars && !multisampled {
                        let bars = self.pipelines[self.bars];
                        let range = batch.over as usize..quads.len();
                        calls += draw_quads(
                            &mut self.commands,
                            &mut self.runs,
                            &bound,
                            &self.seen,
                            quads,
                            range,
                            (bars, self.shapes_of[self.bars]),
                        );
                    }
                }
                Work::Distance => {
                    // The meshes the lit pass draws, but the specks: the view alone.
                    let placed = self.meshes.as_mut().expect("made for a graph with a distance pass");
                    placed.select(device, batch, 16, batch.view.clip, self.graph.raster.cull);
                    let specks = (batch.specks as usize).min(placed.kept.draws(batch).len());
                    let draws = &placed.kept.draws(batch)[..placed.kept.draws(batch).len() - specks];
                    self.commands.push(Command::Cookie(0));
                    if !draws.is_empty() {
                        let bytes = draws.len() as u64 * MESH_INSTANCE_BYTES as u64;
                        self.commands.push(Command::MeshInstances(placed.instances, bytes));
                    }
                    // Its own fragment cuts a masked part: a pixel holds one surface's
                    // number whole.
                    let with = Drawn {
                        by_material: &self.materials_of[step.pipeline],
                        grounds: 1,
                        pipeline,
                        variants: &self.variants,
                        skinned: &self.skinned,
                        physical: None,
                        over: &self.over,
                        outlines: None,
                        #[cfg(feature = "3d")]
                        many: None,
                        cull: self.graph.raster.cull,
                        masks: false,
                    };
                    calls += draw_meshes::<D>(
                        &mut self.commands,
                        (draws, placed.kept.opaque()),
                        &placed.kept.runs.ranges,
                        &with,
                        placed.group,
                        meshes,
                    );
                    // With `taa`, the view model last as the lit pass draws it: `taa` reads its motion.
                    if self.made.steady.is_some() {
                        let motion = Mode { motion: true, ..Mode::default() };
                        let reset = step.depth.map(|_| (&self.graph.pipelines[step.pipeline], motion));
                        calls +=
                            placed.hold(device, batch, (false, reset), (&mut self.commands, &with, meshes));
                    }
                }
                #[cfg(feature = "mirror")]
                Work::Mirror { .. } => {
                    let placed = self.meshes.as_mut().expect("made for a graph with a mirror pass");
                    let with = Drawn {
                        by_material: &self.materials_of[step.pipeline],
                        grounds: 2,
                        pipeline,
                        variants: &self.variants,
                        skinned: &self.skinned,
                        physical: physical.then_some(&self.physical),
                        over: &self.over,
                        outlines: None,
                        many: None,
                        cull: self.graph.raster.cull,
                        masks: true,
                    };
                    calls +=
                        placed.mirror(device, (batch, meshes, images.len()), cast, &with, &mut self.commands);
                }
                Work::Sky => {
                    // One triangle over the target, when the world has a sky.
                    let placed = self.meshes.as_ref().expect("made for a graph with a sky pass");
                    if batch.view.sky.is_some() {
                        self.commands.push(Command::Pipeline(pipeline));
                        self.commands.push(Command::View(placed.group));
                        self.commands.push(Command::Draw { vertices: 3, first: 0, count: 1 });
                        calls += 1;
                    }
                    if step.bars && !multisampled {
                        let bars = self.pipelines[self.bars];
                        calls += draw_quads(
                            &mut self.commands,
                            &mut self.runs,
                            &bound,
                            &self.seen,
                            quads,
                            batch.over as usize..quads.len(),
                            (bars, self.shapes_of[self.bars]),
                        );
                    }
                }
                Work::Outline { from, to, ring, threshold, strength } => {
                    let numbers = batch.tuned.iter().find(|(name, _)| *name == step.name);
                    let written = step.into.map_or(size, |slot| self.made.sizes[slot]);
                    let pass = rings::Drawn {
                        at,
                        from,
                        to,
                        ring,
                        // A `Pass` gives an outline its strength alone.
                        numbers: [threshold, numbers.map_or(strength, |(_, numbers)| numbers[1])],
                        written,
                        points: if D::window(into) { self.points } else { 1.0 },
                        quads: (self.pipelines[self.bars], self.shapes_of[self.bars]),
                        pipeline,
                    };
                    #[cfg(feature = "masks")]
                    let masked = (self.bars, &mut self.masking);
                    #[cfg(not(feature = "masks"))]
                    let masked = std::marker::PhantomData;
                    let (lists, things) =
                        ((&mut self.commands, &mut self.runs, &bound), (batch, images, meshes));
                    calls += self.rings.draw(device, pass, masked, things, lists);
                    if step.bars {
                        let bars = (self.pipelines[self.bars], self.shapes_of[self.bars]);
                        let range = batch.over as usize..quads.len();
                        calls += draw_quads(
                            &mut self.commands,
                            &mut self.runs,
                            &bound,
                            &self.seen,
                            quads,
                            range,
                            bars,
                        );
                    }
                }
                Work::Effect { threshold, strength, .. } => {
                    let (group, buffer) = self.made.effects[at].expect("made with the targets");
                    let group = self.made.steady.as_ref().map_or(group, |kept| kept.group(at, group));
                    // This frame's numbers: the pass's own, or what the batch gives it.
                    let numbers = batch.tuned.iter().find(|(name, _)| *name == step.name);
                    let numbers =
                        numbers.map_or(crate::batch::own(threshold, strength), |(_, numbers)| *numbers);
                    let (w, h) = self.made.written[at];
                    frost_profile::work("effect_pixels", u64::from(w) * u64::from(h));
                    let steady = self.steady_numbers(at);
                    device
                        .write(buffer, &effect_numbers(self.made.written[at], numbers, &batch.view, &steady));
                    self.commands.push(Command::Pipeline(pipeline));
                    self.commands.push(Command::Effect(group));
                    self.commands.push(Command::Draw { vertices: 3, first: 0, count: 1 });
                    calls += 1;
                    if step.bars && !multisampled {
                        let bars = self.pipelines[self.bars];
                        calls += draw_quads(
                            &mut self.commands,
                            &mut self.runs,
                            &bound,
                            &self.seen,
                            quads,
                            batch.over as usize..quads.len(),
                            (bars, self.shapes_of[self.bars]),
                        );
                    }
                }
            }
            let target = step.into.map_or(Dest::Frame(into), |slot| Dest::Target(self.made.slots[slot]));
            let target = match &self.made.steady {
                Some(kept) => kept.beside(at, target),
                None => target,
            };
            let depth = stencil.or(step.depth.map(|(slot, first)| (self.made.slots[slot], first)));
            let mut clear = clear;
            if step.work == Work::Distance {
                clear = crate::occlusion::NOTHING_AHEAD.map(|byte| f64::from(byte) / 255.0);
            }
            // A mirror is cleared to nothing, alpha 0 where nothing is mirrored.
            #[cfg(feature = "mirror")]
            if step.work.mirrors() {
                clear = [0.0; 4];
            }
            if hdr && matches!(step.work, Work::Meshes | Work::Sky) {
                for c in &mut clear[..3] {
                    *c = f64::from(crate::lit::linear(*c as f32));
                }
            }
            let multisample = multisampled.then(|| self.samples(at)).flatten();
            // An outline that draws nothing has no pass: the frame is as with none.
            let idle = matches!(step.work, Work::Outline { .. }) && self.commands.is_empty() && !step.clear;
            if !idle {
                let commands = &self.commands;
                let clear = step.clear.then_some(clear);
                let things = (images, meshes, &self.seen.sets[..]);
                device.pass(&step.name, target, depth, clear, commands, things, multisample);
                if let Some(kept) = self.made.steady.as_mut() {
                    kept.keep(device, at, (images, meshes, &self.seen.sets[..]));
                }
            }
            if step.bars && multisampled {
                self.commands.clear();
                calls += draw_quads(
                    &mut self.commands,
                    &mut self.runs,
                    &bound,
                    &self.seen,
                    quads,
                    batch.over as usize..quads.len(),
                    (self.pipelines[self.bars], self.shapes_of[self.bars]),
                );
                let things = (images, meshes, &self.seen.sets[..]);
                device.pass("bars", Dest::Frame(into), None, None, &self.commands, things, None);
            }
            self.drawn.push((calls - before) as u32);
            let mut took = started.elapsed();
            if step.work == Work::Meshes {
                if let Some((_, shadow_took)) = shadow_cost.take() {
                    took += shadow_took;
                }
            }
            self.took.push(took.as_secs_f64() * 1000.0);
        }
        frost_profile::count("draw_calls", calls);
        device.submit();
    }
}

/// Bytes an effect's uniform block takes: its target's size, threshold and strength, the
/// lens, its eight more numbers, and `taa`'s reprojection and numbers (`run/steady.rs`).
pub(crate) const EFFECT_BYTES: u64 = 144;

mod effect_numbers;
use effect_numbers::effect_numbers;

mod asked;
#[path = "draws.rs"]
mod draws;
mod made;
mod masks;
mod rings;
mod sent;
mod steady;
#[cfg(feature = "masks")]
mod stencil;
mod survey;
mod warm;
pub use warm::Warm;
#[cfg(feature = "mirror")]
mod mirror;
#[cfg(feature = "mirror")]
pub(crate) use mirror::Part;
mod views;
pub(crate) use views::Read;

#[path = "cast.rs"]
mod cast;

#[cfg(test)]
#[path = "shadow_tests.rs"]
mod shadow_tests;

#[path = "instances.rs"]
pub(crate) mod instances;
#[path = "slots.rs"]
pub(crate) mod slots;
