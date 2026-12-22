//! Meshes on the `wgpu` backend: putting one on the device, and the pipeline of the
//! frame graph's `meshes` pass (`shaders/`), lit and tested against depth.

use crate::batch::MeshData;
use crate::error::GfxError;
use crate::gfx::{plain, Gfx, Wgpu};
use crate::graph::MaterialSpec;
use crate::{Filter, Paint};
use buffers::{GROUND_BUFFERS, MESH_BUFFERS, OUTLINE_BUFFERS};

/// A see-through thing's alpha in a pass `taa` steadies (`Mode::marks`): what is behind kept
/// as much as it lets through, so the target's alpha is what nothing see-through covers, the
/// mask `taa` reads (a whole thing, drawn by a plain pipeline, still writes 1).
const MARKED: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::Zero,
    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
    operation: wgpu::BlendOperation::Add,
};

/// A mesh on the graphics device: its corners and its triangles, or a tiled mesh's levels.
/// It belongs to the [`Gfx`] that made it, and its memory there is freed when it is dropped.
#[derive(Debug)]
pub struct Mesh {
    /// Its corners and triangles: one level for a plain mesh, drawn whole; a tiled mesh's
    /// levels, finest first, a tile at a time.
    pub(crate) levels: Vec<Level>,
    /// Its paint: its pictures, their sampler and their factors.
    pub(crate) paint: wgpu::BindGroup,
    /// A painted ground's layers' atlases (`Paint::own`), bound with its draws as group 3.
    pub(crate) own: Option<wgpu::BindGroup>,
    /// The bytes of every buffer it has on the device.
    held: u64,
    pub(crate) raster: (bool, bool),
    /// Whether its paint is see-through.
    pub(crate) blends: bool,
    /// Whether it is a flat mirror's (`graph::Work::Mirror`): not drawn into it.
    #[cfg(feature = "mirror")]
    pub(crate) mirror: bool,
    /// What a rewrite packs its corners and triangles into, kept so the next asks for no
    /// memory ([`Gfx::rewrite`]).
    packed: Vec<u8>,
    /// Each corner's smoothed normal, which an outline's hull is pushed out along: put on
    /// the device the first time a thing drawn with it is outlined ([`Gfx::hull`]).
    pub(crate) hull: Option<wgpu::Buffer>,
}

/// One level of a mesh on the device.
#[derive(Debug)]
pub(crate) struct Level {
    pub(crate) corners: wgpu::Buffer,
    pub(crate) indices: wgpu::Buffer,
    /// How many corners its triangles name: three a triangle.
    pub(crate) count: u32,
    /// The bytes of one tile's corners; 0 for a plain mesh, whose triangles name corners
    /// in 32 bits (a tile's in 16).
    pub(crate) tile: u64,
}

impl Mesh {
    /// How many triangles it has: a tiled mesh, one tile of its finest level.
    pub fn triangles(&self) -> u32 {
        self.levels[0].count / 3
    }

    /// The bytes of every buffer it holds on the device.
    pub fn device_bytes(&self) -> u64 {
        self.held
    }

    /// Whether its smoothed normals are on the device, for an outline: [`Gfx::hull`].
    pub fn has_hull(&self) -> bool {
        self.hull.is_some()
    }

    /// Draws it into `pass` for the `instances`: whole, or the one `tile` (its level and
    /// its place there) of a tiled mesh; its outline's hull when `outline` is. Returns how
    /// many triangles that draws.
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        instances: std::ops::Range<u32>,
        (tile, outline): (Option<(u32, u32)>, bool),
        indirect: Option<(&wgpu::Buffer, u64)>,
    ) -> u64 {
        let (level, at) = tile.unwrap_or((0, 0));
        let Some(level) = self.levels.get(level as usize) else { return 0 };
        if outline {
            let Some(hull) = &self.hull else { return 0 };
            pass.set_vertex_buffer(2, hull.slice(..));
        }
        if level.tile == 0 {
            pass.set_vertex_buffer(0, level.corners.slice(..));
            pass.set_index_buffer(level.indices.slice(..), wgpu::IndexFormat::Uint32);
        } else {
            // A tile's own run of the level's corners, which its triangles name from 0.
            let from = u64::from(at) * level.tile;
            if from + level.tile > level.corners.size() {
                return 0;
            }
            pass.set_vertex_buffer(0, level.corners.slice(from..from + level.tile));
            pass.set_index_buffer(level.indices.slice(..), wgpu::IndexFormat::Uint16);
        }
        pass.set_bind_group(1, &self.paint, &[]);
        let triangles = u64::from(level.count / 3) * u64::from(instances.end - instances.start);
        if let Some((buffer, offset)) = indirect {
            pass.draw_indexed_indirect(buffer, offset);
        } else {
            pass.draw_indexed(0..level.count, 0, instances);
        }
        triangles
    }
}

/// What a pipeline of meshes draws of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Drawn {
    /// Each lit, blended over what is behind it by its cover.
    Lit,
    /// A 3D game's specks: their light added, what is behind covered by their alpha.
    Specks,
    /// How far ahead of the eye each is, for ambient occlusion.
    Distance,
    /// Conservative opaque depth only, before a dense lit pass.
    Depth,
}

use crate::gfx::slots::Group as Slotted;

/// What every mesh pipeline shares, made when the first is built.
#[derive(Debug)]
pub(crate) struct MeshParts {
    /// The view's group and a part's paint: groups 0 and 1 of every lit pipeline (2 is the
    /// spot's cookie, the quads' image layout), counted against WebGL2's slots (`gfx/slots.rs`).
    pub(crate) view: Slotted,
    pub(crate) paint: Slotted,
    layout: wgpu::PipelineLayout,
    /// The sky's: the view alone.
    sky_layout: wgpu::PipelineLayout,
    /// What the shadow pass binds as group 0: the view alone (the map is what it draws).
    pub(crate) shadow_layout: wgpu::BindGroupLayout,
    pub(crate) shadow_pipeline_layout: wgpu::PipelineLayout,
    /// How the sun's map is read: compared, smooth between its pixels, held at its edges.
    pub(crate) shadow_sampler: wgpu::Sampler,
    /// The map bound when no shadows are cast: one pixel, never read.
    pub(crate) no_shadow: wgpu::TextureView,
    /// Smooth between pixels and levels, and repeating: how a surface's pictures are read.
    pub(crate) sampler: wgpu::Sampler,
    /// What a part has not: white (a base colour, a surface, a glow: each its factors
    /// alone) and a flat normal.
    pub(crate) white: wgpu::TextureView,
    flat: wgpu::TextureView,
    /// What a mesh no joint bends binds for its corners' joints, and a frame with no joints
    /// picture for its joints: one texel, never read.
    pub(crate) no_skin: wgpu::TextureView,
    /// A material's own pictures (`MaterialSpec::pictures`), group 3 of the pipelines of a
    /// material that names any, which take `pictured` in place of `layout`; and of those
    /// that read a flat mirror, its target in their place (`gfx/pass.rs`).
    pub(crate) material: Slotted,
    pictured: wgpu::PipelineLayout,
    /// A game with baked light's view and the layouts over it (`gfx/baked.rs`).
    #[cfg(feature = "baked")]
    pub(crate) baked: super::gfx::baked::Layouts,
}

impl Gfx {
    /// Puts a mesh on the device, painted with `paint`. Fails with [`GfxError::Graph`] for
    /// one whose triangles are not whole or name a corner it does not have.
    pub fn mesh(&mut self, data: &MeshData, paint: &Paint<'_>) -> Result<Mesh, GfxError> {
        self.runner.forget_shadows();
        crate::batch::check_mesh(data)?;
        let (raster, blends) = ((paint.double_sided, paint.glow_factor[3] > 0.0), paint.blend);
        // What its paint draws with is made now, as it loads (`run/warm.rs`).
        let needs = crate::Warm { masked: raster.1, over: blends, ..Default::default() };
        self.runner.warm(&mut self.wgpu, needs);
        let skin = crate::skin::corner_texels(data);
        let skin_bytes = skin.as_ref().map_or(0, |(bytes, _)| bytes.len() as u64);
        let skin = skin.map(|(bytes, rows)| self.wgpu.float_picture(rows, Some(&bytes)));
        let skin = skin.map(|texture| texture.create_view(&wgpu::TextureViewDescriptor::default()));
        // A flat mirror's part says so (`Runner::mirrored`).
        #[cfg(feature = "mirror")]
        let mirrored = self.runner.mirrored(paint);
        #[cfg(feature = "mirror")]
        let (paint, mirror) = (&mirrored, mirrored.mirror);
        let own = self.wgpu.own_group(paint);
        let (paint, mut held) = self.paint_group(paint, skin.as_ref());
        held += skin_bytes;
        let indices: Vec<u8> = data.indices.iter().flat_map(|index| index.to_le_bytes()).collect();
        let packed = data.corners();
        let corners = self.wgpu.filled(&packed, wgpu::BufferUsages::VERTEX);
        let indices = self.wgpu.filled(&indices, wgpu::BufferUsages::INDEX);
        held += corners.size() + indices.size();
        let level = Level { corners, indices, count: data.indices.len() as u32, tile: 0 };
        crate::gfx::Held::Buffer.add(held);
        Ok(Mesh {
            held,
            levels: vec![level],
            paint,
            own,
            raster,
            blends,
            #[cfg(feature = "mirror")]
            mirror,
            packed: Vec::new(),
            hull: None,
        })
    }

    /// Writes `data`'s corners and triangles over those of `mesh`, a plain mesh with no
    /// joints, painted as it was: into the buffers it has on the device while they are large
    /// enough, so a mesh rewritten every frame makes no buffer and asks for no memory; into
    /// larger ones, made once, when they are not. Fails as [`Gfx::mesh`] does, and for a
    /// tiled or a skinned mesh, leaving it as it was.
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
        *held += self.wgpu.write_over(&mut level.corners, packed, wgpu::BufferUsages::VERTEX);
        data.indices_into(packed);
        *held += self.wgpu.write_over(&mut level.indices, packed, wgpu::BufferUsages::INDEX);
        level.count = data.indices.len() as u32;
        // An outline's smoothed normals follow the corners.
        if let Some(hull) = hull {
            data.smoothed_into(packed);
            *held += self.wgpu.write_over(hull, packed, wgpu::BufferUsages::VERTEX);
        }
        Ok(())
    }

    /// Puts `mesh`'s smoothed normals on the device, from `data`, what it was made from:
    /// each corner's own, or its seam's. What an outline of a thing drawn with it needs
    /// (`outlines.rs`), and only that: a mesh no outlined thing draws never has them.
    pub fn hull(&mut self, mesh: &mut Mesh, data: &MeshData) {
        if mesh.hull.is_some() || mesh.levels.len() != 1 || mesh.levels[0].tile != 0 {
            return;
        }
        let mut bytes = Vec::new();
        data.smoothed_into(&mut bytes);
        let buffer = self.wgpu.filled(&bytes, wgpu::BufferUsages::VERTEX);
        mesh.held += buffer.size();
        crate::gfx::Held::Buffer.add(buffer.size());
        mesh.hull = Some(buffer);
    }

    /// Puts a tiled mesh on the device, painted with `paint`: each level a buffer of every
    /// tile's corners and one of the triangles they share. Fails with [`GfxError::Graph`]
    /// for one whose tiles or triangles are not whole or name a corner a tile has not.
    pub fn tiled(&mut self, levels: &[crate::TileLevel], paint: &Paint<'_>) -> Result<Mesh, GfxError> {
        self.runner.forget_shadows();
        crate::tiles::check_tiles(levels)?;
        let (raster, blends) = ((paint.double_sided, paint.glow_factor[3] > 0.0), paint.blend);
        // A flat mirror's part says so (`Runner::mirrored`).
        #[cfg(feature = "mirror")]
        let mirrored = self.runner.mirrored(paint);
        #[cfg(feature = "mirror")]
        let (paint, mirror) = (&mirrored, mirrored.mirror);
        let own = self.wgpu.own_group(paint);
        let (paint, mut held) = self.paint_group(paint, None);
        let mut made = Vec::with_capacity(levels.len());
        for level in levels {
            let indices: Vec<u8> = level.indices.iter().flat_map(|index| index.to_le_bytes()).collect();
            let corners = self.wgpu.filled(&level.packed, wgpu::BufferUsages::VERTEX);
            let indices = self.wgpu.filled(&indices, wgpu::BufferUsages::INDEX);
            held += corners.size() + indices.size();
            let tile = u64::from(level.corners) * crate::tiles::GROUND_CORNER_BYTES;
            made.push(Level { corners, indices, count: level.indices.len() as u32, tile });
        }
        crate::gfx::Held::Buffer.add(held);
        Ok(Mesh {
            held,
            levels: made,
            paint,
            own,
            raster,
            blends,
            #[cfg(feature = "mirror")]
            mirror,
            packed: Vec::new(),
            hull: None,
        })
    }

    /// A part's paint bound for the mesh pipelines, with its corners' joints when it is
    /// skinned, and the bytes of its factors' buffer.
    fn paint_group(&mut self, paint: &Paint<'_>, skin: Option<&wgpu::TextureView>) -> (wgpu::BindGroup, u64) {
        self.wgpu.mesh_parts();
        let numbers: Vec<u8> = paint.numbers().iter().flat_map(|value| value.to_le_bytes()).collect();
        let factors = self.wgpu.filled(&numbers, wgpu::BufferUsages::UNIFORM);
        let samplers = self
            .wgpu
            .file_samplers
            .then(|| paint.samplers.map(|sampler| self.wgpu.material_sampler(sampler)));
        let (device, queue, layout) = (&self.wgpu.device, &self.wgpu.queue, &self.wgpu.image_layout);
        let view = |picture, none| crate::gfx::view_of(picture, none, (device, queue, layout));
        let parts = self.wgpu.meshes.as_ref().expect("made just above");
        let views = [
            view(paint.base, &parts.white),
            view(paint.normal, &parts.flat),
            view(paint.surface, &parts.white),
            view(paint.glow, &parts.white),
        ];
        let mut entries: Vec<wgpu::BindGroupEntry<'_>> = views
            .iter()
            .enumerate()
            .map(|(at, view)| wgpu::BindGroupEntry {
                binding: at as u32,
                resource: wgpu::BindingResource::TextureView(view),
            })
            .collect();
        entries.push(wgpu::BindGroupEntry {
            binding: 4,
            resource: wgpu::BindingResource::Sampler(samplers.as_ref().map_or(&parts.sampler, |s| &s[0])),
        });
        entries.push(wgpu::BindGroupEntry { binding: 5, resource: factors.as_entire_binding() });
        entries.push(wgpu::BindGroupEntry {
            binding: 6,
            resource: wgpu::BindingResource::TextureView(view(paint.occlusion, &parts.white)),
        });
        for at in 1..5 {
            entries.push(wgpu::BindGroupEntry {
                binding: at as u32 + 6,
                resource: wgpu::BindingResource::Sampler(
                    samplers.as_ref().map_or(&parts.sampler, |s| &s[at]),
                ),
            });
        }
        entries.push(wgpu::BindGroupEntry {
            binding: 11,
            resource: wgpu::BindingResource::TextureView(skin.unwrap_or(&parts.no_skin)),
        });
        let group = self.wgpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frost paint"),
            layout: &parts.paint.layout,
            entries: &entries,
        });
        (group, factors.size())
    }
}

impl Wgpu {
    /// Writes `bytes`, whole words, at the start of `buffer` when it has room for them, else
    /// into a buffer for `usage` made for them in its place; returns how many bytes larger
    /// that one is.
    fn write_over(&self, buffer: &mut wgpu::Buffer, bytes: &[u8], usage: wgpu::BufferUsages) -> u64 {
        if bytes.len() as u64 <= buffer.size() {
            self.queue.write_buffer(buffer, 0, bytes);
            return 0;
        }
        let grown = self.filled(bytes, usage);
        let more = grown.size() - buffer.size();
        crate::gfx::Held::Buffer.add(more);
        *buffer = grown;
        more
    }

    /// A buffer for `usage` holding `bytes`, its size rounded up to whole words.
    fn filled(&self, bytes: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
        let size = (bytes.len() as u64).next_multiple_of(4);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frost mesh"),
            size,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if size == bytes.len() as u64 {
            self.queue.write_buffer(&buffer, 0, bytes);
        } else {
            let mut padded = bytes.to_vec();
            padded.resize(size as usize, 0);
            self.queue.write_buffer(&buffer, 0, &padded);
        }
        buffer
    }
}

impl Wgpu {
    /// What mesh pipelines share, made the first time one is asked for.
    pub(crate) fn mesh_parts(&mut self) -> &MeshParts {
        let (device, queue, image_layout) = (&self.device, &self.queue, &self.image_layout);
        self.meshes.get_or_insert_with(|| {
            let uniform = |binding, visibility| wgpu::BindGroupLayoutEntry {
                binding,
                visibility,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            };
            // A picture of joints (`skin.rs`), read whole by the vertex stage.
            let floats = |binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            };
            let view = Slotted::new(
                device,
                "frost view",
                &[
                    // The frame's floats: the physical sky's data, then the joints (`skin.rs`).
                    wgpu::BindGroupLayoutEntry {
                        visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                        ..floats(6)
                    },
                    uniform(0, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT),
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                        count: None,
                    },
                    // The shadow atlas of the point and spot lights besides the one spot.
                    wgpu::BindGroupLayoutEntry {
                        binding: 5,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // The ambient occlusion a lit pass reads whole pixels of.
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // How far ahead each surface is, which ambient occlusion's lit pass and
                    // an outline's hull read whole pixels of (`occlusion.wgsl`, `outline.wgsl`).
                    wgpu::BindGroupLayoutEntry {
                        binding: 8,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            );
            let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("frost shadow"),
                entries: &[uniform(0, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT), floats(6)],
            });
            let picture = |binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            };
            // A part's pictures and their sampler are read where a ground's grass is placed.
            let placed = |binding| wgpu::BindGroupLayoutEntry {
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ..picture(binding)
            };
            let paint = Slotted::new(
                device,
                "frost paint",
                &[
                    placed(0),
                    placed(1),
                    placed(2),
                    placed(3),
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    // A tiled ground's grid is read where its corners are placed.
                    uniform(5, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT),
                    placed(6),
                    sampler_entry(7),
                    sampler_entry(8),
                    sampler_entry(9),
                    sampler_entry(10),
                    floats(11),
                ],
            );
            let image = Slotted::of(image_layout.clone(), &crate::gfx::image_entries());
            let material =
                Slotted::new(device, "frost material pictures", &[picture(0), picture(1), sampler_entry(2)]);
            let slotted = crate::gfx::slots::layout;
            // The view, then a part's paint, then the spot's cookie; and a material's own.
            let layout = slotted(device, "frost mesh", &[&view, &paint, &image]);
            let pictured = slotted(device, "frost mesh with pictures", &[&view, &paint, &image, &material]);
            let sky_layout = slotted(device, "frost sky", &[&view]);
            #[cfg(feature = "baked")]
            let baked = super::gfx::baked::Layouts::new(device, [&paint, &image, &material]);
            let shadow_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("frost shadow"),
                bind_group_layouts: &[Some(&shadow_layout), Some(&paint.layout)],
                immediate_size: 0,
            });
            let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("frost shadow"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                // Reversed depth: a point as near the sun as the map or nearer is lit.
                compare: Some(wgpu::CompareFunction::GreaterEqual),
                ..wgpu::SamplerDescriptor::default()
            });
            let no_shadow = device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("frost no shadow"),
                    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Depth32Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default());
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("frost paint"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..wgpu::SamplerDescriptor::default()
            });
            let pixel = |rgba: [u8; 4]| {
                plain(device, queue, image_layout, (1, 1), (&[&rgba], crate::Texels::Rgba8), Filter::Nearest)
                    .view
                    .clone()
            };
            let no_skin = device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("frost no skin"),
                    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba32Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default());
            MeshParts {
                view,
                paint,
                layout,
                sky_layout,
                shadow_layout,
                shadow_pipeline_layout,
                shadow_sampler,
                no_shadow,
                sampler,
                white: pixel([255; 4]),
                flat: pixel([128, 128, 255, 255]),
                no_skin,
                material,
                pictured,
                #[cfg(feature = "baked")]
                baked,
            }
        })
    }

    /// The view's uniform `buffer` bound as group 0 of the meshes, with the depth targets
    /// `maps` as the sun's and the spot's shadow maps (a pixel never read for None), the
    /// targets `[shade, ahead]` as the ambient occlusion and how far ahead each surface is
    /// (each a white pixel for None) and the frame's picture `joints`: the physical sky's
    /// data atop the joints (`skin.rs`).
    pub(crate) fn view_group(
        &mut self,
        buffer: u32,
        maps: [Option<u32>; 3],
        [shade, ahead]: [Option<u32>; 2],
        joints: u32,
        data: crate::run::Read<'_>,
    ) -> wgpu::BindGroup {
        // A game with baked light's binds its grid too (`gfx/baked.rs`).
        #[cfg(feature = "baked")]
        if data.bakes {
            return self.baked_view_group(buffer, maps, [shade, ahead], joints, data);
        }
        let buffer = self.buffers[buffer as usize].as_ref().expect("a buffer this device made").clone();
        #[cfg(not(feature = "baked"))]
        let _ = data;
        let joints = self.joints_view(joints);
        let parts = self.mesh_parts();
        let (layout, sampler) = (parts.view.layout.clone(), parts.shadow_sampler.clone());
        let (none, white) = (parts.no_shadow.clone(), parts.white.clone());
        let target = |target: Option<u32>| {
            target.and_then(|target| self.targets.get(target as usize)?.as_ref()).map(|(_, view)| view)
        };
        let texture = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frost view"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                texture(1, target(maps[0]).unwrap_or(&none)),
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
                texture(3, target(maps[1]).unwrap_or(&none)),
                texture(4, target(shade).unwrap_or(&white)),
                texture(8, target(ahead).unwrap_or(&white)),
                texture(5, target(maps[2]).unwrap_or(&none)),
                texture(6, &joints),
            ],
        })
    }

    /// The lit meshes' shader with material `material`'s functions (0: none), reading
    /// what `lit` says (ambient occlusion, a mirror). A module the device refuses is said of the
    /// project's own file and line.
    pub(crate) fn mesh_module(
        &mut self,
        materials: &[MaterialSpec],
        material: u32,
        mode: crate::raster::Mode,
        lit: crate::graph::Lit,
    ) -> Result<wgpu::ShaderModule, GfxError> {
        // A program without 3D has no mesh pipelines ([`crate::Three`]).
        if crate::Three::new().is_none() {
            return Err(GfxError::Graph { reason: "meshes are 3D, and this program has none".to_owned() });
        }
        let wgsl = crate::stage::specialize(crate::stage::module(materials, material, mode.hdr, lit), mode);
        self.module("frost mesh", wgsl)
            .map_err(|error| GfxError::Graph { reason: crate::stage::refused(materials, material, &error) })
    }

    /// The pipeline of the sun's shadow map with `shader`: its corners placed as the lit
    /// pipeline places them, into reversed depth alone, no colour; a ground's tiles' when
    /// `ground` is.
    pub(crate) fn shadow_pass_pipeline(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        shader: &wgpu::ShaderModule,
        material: u32,
    ) -> wgpu::RenderPipeline {
        // A ground's tiles, a square cleared to far (`kept.rs`), or a mesh.
        let (entry, buffers, compare): (_, &[Option<wgpu::VertexBufferLayout<'_>>], _) = match material {
            crate::stage::GROUND => ("ground_shadow_vertex", &GROUND_BUFFERS, wgpu::CompareFunction::Greater),
            crate::stage::FAR => ("far_vertex", &[], wgpu::CompareFunction::Always),
            _ => ("shadow_vertex", &MESH_BUFFERS, wgpu::CompareFunction::Greater),
        };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("frost shadow"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers,
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(compare),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        })
    }

    /// The layouts of the mesh pipelines: the lit ones', the sky's, the shadow pass's and
    /// the lit ones' of a material with pictures of its own. A pipeline is built on another
    /// thread (`gfx/later.rs`), with its own hold on each.
    pub(crate) fn mesh_layouts(&mut self) -> [wgpu::PipelineLayout; 4] {
        let parts = self.mesh_parts();
        [
            parts.layout.clone(),
            parts.sky_layout.clone(),
            parts.shadow_pipeline_layout.clone(),
            parts.pictured.clone(),
        ]
    }

    /// A material's or an effect's own pictures, in their layout: the frame's `pictures` by
    /// number (0, or one it has not, as white), each read through the surfaces' sampler,
    /// which repeats.
    pub(crate) fn material_group(
        &mut self,
        images: &[crate::Image],
        pictures: [u32; crate::stage::PICTURES],
    ) -> wgpu::BindGroup {
        let (device, queue, layout) = (self.device.clone(), self.queue.clone(), self.image_layout.clone());
        let parts = self.mesh_parts();
        let view = |at: usize| {
            let image = pictures[at].checked_sub(1).and_then(|at| images.get(at as usize));
            wgpu::BindingResource::TextureView(crate::gfx::view_of(
                image,
                &parts.white,
                (&device, &queue, &layout),
            ))
        };
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frost material pictures"),
            layout: &parts.material.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: view(0) },
                wgpu::BindGroupEntry { binding: 1, resource: view(1) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&parts.sampler) },
            ],
        })
    }

    /// The pipeline of lit meshes into `format` with `shader`, tested against reversed
    /// depth when `depth` is true; for `material` [`crate::stage::GROUND`] a ground's tiles
    /// in its layers, for [`crate::stage::GROUND_PLAIN`] in its colour, for
    /// [`crate::stage::PAINTED`] in its painted layers, for [`crate::stage::GRASS`] its grass.
    /// [`Drawn::Specks`] are blended premultiplied, each its light added and what is behind
    /// it covered by its alpha, testing depth without writing it, as a see-through thing's
    /// pipeline does (`mode.over`);
    /// [`Drawn::Distance`] is how far ahead each surface is, written whole, and with
    /// `mode.motion` each surface's motion as a second target (`shaders/motion.wgsl`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mesh_pipeline(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        format: wgpu::TextureFormat,
        depth: bool,
        shader: &wgpu::ShaderModule,
        material: u32,
        drawn: Drawn,
        mode: crate::raster::Mode,
    ) -> wgpu::RenderPipeline {
        let layered = material == crate::stage::GROUND;
        let painted = material == crate::stage::PAINTED;
        let grass = material == crate::stage::GRASS;
        let ground = layered || painted || material == crate::stage::GROUND_PLAIN;
        let adds = drawn == Drawn::Specks;
        let fragment = match (drawn, ground, layered) {
            (Drawn::Distance, true, _) if mode.motion => "ground_moving_distance_fragment",
            (Drawn::Distance, false, _) if mode.motion => "moving_distance_fragment",
            (Drawn::Distance, true, _) => "ground_distance_fragment",
            (Drawn::Distance, false, _) => "distance_fragment",
            (_, _, true) => "ground_fragment",
            _ if painted => "painted_fragment",
            _ if grass => "grass_fragment",
            _ if mode.outline => "outline_fragment",
            (Drawn::Specks, _, _) => "speck_fragment",
            _ => "mesh_fragment",
        };
        let (entry, buffers): (_, &[_]) = match (ground, mode.outline) {
            _ if grass => ("grass_vertex", &MESH_BUFFERS),
            (true, _) => ("ground_vertex", &GROUND_BUFFERS),
            (false, true) => ("outline_vertex", &OUTLINE_BUFFERS),
            (false, false) => ("mesh_vertex", &MESH_BUFFERS),
        };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("frost mesh"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers,
            },
            // Both faces are drawn: a room is seen from inside its walls. A part that is
            // see-through writes its colour premultiplied by its alpha and is blended over
            // what is behind it; any other writes alpha 1, which this blend leaves as it is.
            // An outline's hull is the faces turned away alone.
            primitive: wgpu::PrimitiveState {
                cull_mode: match mode.side {
                    _ if mode.outline => Some(wgpu::Face::Front),
                    1 => Some(wgpu::Face::Front),
                    2 => Some(wgpu::Face::Back),
                    _ => (mode.faces != 0).then_some(wgpu::Face::Back),
                },
                front_face: if mode.faces == 2 { wgpu::FrontFace::Cw } else { wgpu::FrontFace::Ccw },
                ..Default::default()
            },
            depth_stencil: depth.then_some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                // An outline's hull is drawn before its thing writing none, and after it
                // writing where the line is (`outlines.rs`).
                depth_write_enabled: Some(!adds && !mode.over && (!mode.outline || mode.after)),
                // Reversed: nearer is more. An outline's hull decides itself what hides it
                // (`outline.wgsl`).
                depth_compare: Some(if mode.outline {
                    wgpu::CompareFunction::Always
                } else {
                    wgpu::CompareFunction::Greater
                }),
                stencil: wgpu::StencilState::default(),
                // A little farther keeps strict Greater in the lit pass. Equal would change
                // the winner of coplanar surfaces from first to last. One unit was too few:
                // two pipelines round the same vertex differently (crowd/held lost two pixels).
                // More only rejects less, since the lit pass still tests depth itself.
                bias: wgpu::DepthBiasState {
                    constant: if drawn == Drawn::Depth || mode.motion { -64 } else { 0 }, // `taa`'s too
                    ..Default::default()
                },
            }),
            multisample: wgpu::MultisampleState {
                count: mode.samples,
                alpha_to_coverage_enabled: mode.coverage,
                ..Default::default()
            },
            fragment: (drawn != Drawn::Depth).then_some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(fragment),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[
                    Some(wgpu::ColorTargetState {
                        format,
                        blend: match drawn {
                            _ if mode.coverage => None,
                            // See-through under `taa`: alpha is what nothing see-through covers.
                            Drawn::Lit | Drawn::Specks if mode.marks && (adds || mode.over) => {
                                Some(wgpu::BlendState {
                                    alpha: MARKED,
                                    ..wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING
                                })
                            }
                            Drawn::Lit | Drawn::Specks => {
                                Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)
                            }
                            // The four bytes of a number are never blended.
                            Drawn::Distance | Drawn::Depth => None,
                        },
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                    // A distance pass's for `taa` writes each surface's motion beside it.
                    mode.motion.then_some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba16Float,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                ][..1 + usize::from(mode.motion)],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// The depth reset before a view model (`run/views.rs`) in a pass into `format`, and the
    /// motion beside it in a distance pass for `taa`: one triangle over the target at the far
    /// depth, compared with nothing, writing no colour.
    pub(crate) fn reset_pipeline(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        shader: &wgpu::ShaderModule,
        format: wgpu::TextureFormat,
        mode: crate::raster::Mode,
    ) -> wgpu::RenderPipeline {
        let none = wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::empty() };
        let motion = wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba16Float, ..none.clone() };
        let targets = [Some(none), Some(motion)];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("frost depth reset"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("reset_vertex"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState { count: mode.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("reset_fragment"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &targets[..1 + usize::from(mode.motion)],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// The sky's pipeline into `format`: one triangle over the target, bound to the view.
    pub(crate) fn sky_pipeline(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        shader: &wgpu::ShaderModule,
        format: wgpu::TextureFormat,
        mode: crate::raster::Mode,
    ) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("frost sky"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("sky_vertex"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState { count: mode.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("sky_fragment"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}
impl Wgpu {
    fn material_sampler(&self, sampler: crate::Sampler) -> wgpu::Sampler {
        let [u, v, mag, min, mip, anisotropy] = sampler.numbers();
        let wrap = |v| match v {
            1 => wgpu::AddressMode::MirrorRepeat,
            2 => wgpu::AddressMode::ClampToEdge,
            _ => wgpu::AddressMode::Repeat,
        };
        let filter = |v| if v == 1 { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest };
        self.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wrap(u),
            address_mode_v: wrap(v),
            mag_filter: filter(mag),
            min_filter: filter(min),
            mipmap_filter: if mip == 2 {
                wgpu::MipmapFilterMode::Linear
            } else {
                wgpu::MipmapFilterMode::Nearest
            },
            lod_max_clamp: if mip == 0 { 0.0 } else { 32.0 },
            anisotropy_clamp: if self.anisotropy { anisotropy as u16 } else { 1 },
            ..Default::default()
        })
    }
}

#[path = "mesh_buffers.rs"]
mod buffers;
