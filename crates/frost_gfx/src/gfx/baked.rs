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
    pub(crate) view: wgpu::BindGroupLayout,
    /// The lit meshes', the sky's and the lit meshes' of a material with pictures of its own.
    pipelines: [wgpu::PipelineLayout; 3],
}

impl Layouts {
    /// The view with the grid, its nine bindings as `mesh.rs` makes the plain view's (kept
    /// apart, so a program without baked light makes that one as it always did) and the
    /// grid's two after; and the lit, sky and pictured layouts over it, then `[paint, image,
    /// material]` as the plain ones have them.
    pub(crate) fn new(device: &wgpu::Device, [paint, image, material]: [&wgpu::BindGroupLayout; 3]) -> Self {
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
            // The joints, read whole by the vertex stage (`skin.rs`).
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: wgpu::ShaderStages::VERTEX,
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
            fragment(7, texture(float(false), d2)),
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
        let view = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frost view, baked"),
            entries: &entries,
        });
        let over = |label, after: &[Option<&wgpu::BindGroupLayout>]| {
            let mut layouts = vec![Some(&view)];
            layouts.extend_from_slice(after);
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &layouts,
                immediate_size: 0,
            })
        };
        let pipelines = [
            over("frost mesh, baked", &[Some(paint), Some(image)]),
            over("frost sky, baked", &[]),
            over("frost mesh with pictures, baked", &[Some(paint), Some(image), Some(material)]),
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
        let sky = self.sky_texture(data.sky);
        let grid = self.baked_texture(data.baked);
        let grid_sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("frost baked"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let joints = self.joints_view(joints);
        let parts = self.mesh_parts();
        let (layout, sampler) = (parts.baked.view.clone(), parts.shadow_sampler.clone());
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
                texture(7, &sky),
                texture(6, &joints),
                texture(9, &grid),
                wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::Sampler(&grid_sampler) },
            ],
        })
    }

    /// The baked light's texture (`baked.rs`): made once a grid, kept while the frame has
    /// that grid; a texel of nothing for None.
    fn baked_texture(&mut self, baked: Option<&crate::Baked>) -> wgpu::TextureView {
        let (size, bytes) = match baked {
            Some(baked) => (baked.size(), baked.shared()),
            None => ([1, 1, 1], Arc::new(vec![0; 8])),
        };
        let kept = self.baked.take().filter(|(kept, _)| Arc::ptr_eq(kept, &bytes));
        let texture = match kept {
            Some((_, texture)) => texture,
            None => {
                let [width, height, depth] = size;
                let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("frost baked"),
                    size: wgpu::Extent3d { width, height, depth_or_array_layers: depth },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D3,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                self.queue.write_texture(
                    texture.as_image_copy(),
                    &bytes,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(width * 8),
                        rows_per_image: Some(height),
                    },
                    wgpu::Extent3d { width, height, depth_or_array_layers: depth },
                );
                texture
            }
        };
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        if baked.is_some() {
            self.baked = Some((bytes, texture));
        }
        view
    }
}
