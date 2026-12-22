//! Baked light on `wgpu` (the `baked` feature): the view of a game with it, which binds the
//! grid, a 3D texture of half floats the card filters, and its sampler as bindings 9 and 10
//! (`shaders/baked.wgsl`), and the lit, sky and pictured pipelines' layouts over it. A game
//! with none binds the view as it was before there was a bake.
use std::sync::Arc;

use super::Wgpu;

/// A game with baked light's view layout and the layouts over it.
#[derive(Debug)]
pub(crate) struct Layouts {
    /// The view with the grid and its sampler.
    pub(crate) view: crate::gfx::slots::Group,
    /// The lit meshes', the sky's and the lit meshes' of a material with pictures of its own.
    pipelines: [wgpu::PipelineLayout; 3],
}

impl Layouts {
    /// The view with the grid, its eight bindings as `mesh.rs` makes the plain view's (kept
    /// apart, so a program without baked light makes that one as it always did) and the
    /// grid's two after; and the lit, sky and pictured layouts over it, then `[paint, image,
    /// material]` as the plain ones have them.
    pub(crate) fn new(
        device: &wgpu::Device,
        [paint, image, material]: [&crate::gfx::slots::Group; 3],
    ) -> Self {
        let fragment = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = |sample_type, view_dimension| wgpu::BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        };
        let (d2, depth) = (wgpu::TextureViewDimension::D2, wgpu::TextureSampleType::Depth);
        let float = |filterable| wgpu::TextureSampleType::Float { filterable };
        let entries = [
            // The frame's floats: the physical sky's data, then the joints (`skin.rs`).
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: texture(float(false), d2),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            fragment(1, texture(depth, d2)),
            fragment(3, texture(depth, d2)),
            fragment(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
            fragment(5, texture(depth, d2)),
            fragment(4, texture(float(true), d2)),
            fragment(8, texture(float(true), d2)),
            // The baked light, a 3D grid the card filters, and its sampler (`baked.wgsl`).
            fragment(9, texture(float(true), wgpu::TextureViewDimension::D3)),
            fragment(10, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ];
        let view = crate::gfx::slots::Group::new(device, "frost view, baked", &entries);
        let over = crate::gfx::slots::layout;
        let pipelines = [
            over(device, "frost mesh, baked", &[&view, paint, image]),
            over(device, "frost sky, baked", &[&view]),
            over(device, "frost mesh with pictures, baked", &[&view, paint, image, material]),
        ];
        Self { view, pipelines }
    }
}

impl Wgpu {
    /// [`Wgpu::mesh_layouts`] over the view of a game with baked light.
    pub(crate) fn baked_layouts(&mut self) -> [wgpu::PipelineLayout; 4] {
        let parts = self.mesh_parts();
        let [lit, sky, pictured] = parts.baked.pipelines.clone();
        [lit, sky, parts.shadow_pipeline_layout.clone(), pictured]
    }

    /// [`Wgpu::view_group`] of a game with baked light: the same bindings, and its grid (a
    /// texel of nothing until it is there) and its own sampler, linear and held to its
    /// edges, as bindings 9 and 10.
    pub(crate) fn baked_view_group(
        &mut self,
        buffer: u32,
        maps: [Option<u32>; 3],
        [shade, ahead]: [Option<u32>; 2],
        joints: u32,
        data: crate::run::Read<'_>,
    ) -> wgpu::BindGroup {
        let buffer = self.buffers[buffer as usize].as_ref().expect("a buffer this device made").clone();
        let grid = self.baked_texture(data.baked);
        let grid_sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("frost baked"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let joints = self.joints_view(joints);
        let parts = self.mesh_parts();
        let (layout, sampler) = (parts.baked.view.layout.clone(), parts.shadow_sampler.clone());
        let (none, white) = (parts.no_shadow.clone(), parts.white.clone());
        let target = |target: Option<u32>| {
            target.and_then(|target| self.targets.get(target as usize)?.as_ref()).map(|(_, view)| view)
        };
        let texture = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frost view, baked"),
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
                texture(9, &grid),
                wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::Sampler(&grid_sampler) },
            ],
        })
    }

    /// The baked light's texture (`baked.rs`): made once a size, kept while the frame has a
    /// grid of that size, and written again when its texels are others (live light); a
    /// texel of nothing for None.
    fn baked_texture(&mut self, baked: Option<&crate::Baked>) -> wgpu::TextureView {
        let Some(baked) = baked else {
            return self.texture_of([1, 1, 1], &[0; 8]).create_view(&wgpu::TextureViewDescriptor::default());
        };
        self.write_baked(baked);
        let (_, texture) = self.baked.as_ref().expect("written just now");
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    }

    /// Puts `baked`'s texels in the texture kept for it: the one kept when it is the same
    /// size (written again only when its texels are others), else a new one.
    pub(crate) fn write_baked(&mut self, baked: &crate::Baked) {
        let bytes = baked.shared();
        let size = baked.size();
        match self.baked.take() {
            Some((kept, texture)) if Arc::ptr_eq(&kept, &bytes) => self.baked = Some((kept, texture)),
            Some((_, texture))
                if [texture.width(), texture.height(), texture.depth_or_array_layers()] == size =>
            {
                self.write_texels(&texture, size, &bytes);
                self.baked = Some((bytes, texture));
            }
            _ => {
                let texture = self.texture_of(size, &bytes);
                self.baked = Some((bytes, texture));
            }
        }
    }

    /// A 3D texture of half floats `size` texels, holding `bytes`.
    fn texture_of(&self, [width, height, depth]: [u32; 3], bytes: &[u8]) -> wgpu::Texture {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("frost baked"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: depth },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            // Live light on the card writes it from compute where the device can (`relight.rs`).
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | if self.relights() {
                    wgpu::TextureUsages::STORAGE_BINDING
                } else {
                    wgpu::TextureUsages::empty()
                },
            view_formats: &[],
        });
        self.write_texels(&texture, [width, height, depth], bytes);
        texture
    }

    pub(crate) fn write_texels(
        &self,
        texture: &wgpu::Texture,
        [width, height, depth]: [u32; 3],
        bytes: &[u8],
    ) {
        self.queue.write_texture(
            texture.as_image_copy(),
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 8),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: depth },
        );
    }
}
