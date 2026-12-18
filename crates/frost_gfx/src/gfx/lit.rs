//! 2D lights on `wgpu` (the `lights2d` feature): the quads' group 0 with the lights' block
//! beside the camera (binding 1, read by the fragment stage), the block's one buffer, and
//! the lit quads' module, made the first time a lit pipeline is asked for; with
//! `shadows2d` the shadowed lights' maps too (binding 2), which a game with no `Occluder`
//! has no use for and is built without.

use super::{put, Wgpu};
use crate::batch::INSTANCE_BYTES;
#[cfg(feature = "shadows2d")]
use crate::lit2d::shadows::{BINS, SHADOWED2D};
use crate::lit2d::BLOCK_BYTES;

/// What the device keeps for the lit quads.
#[derive(Debug)]
pub(crate) struct Lit {
    /// The lights' block, bound beside every camera.
    buffer: wgpu::Buffer,
    /// The shadowed lights' maps, a row of 32-bit float texels each (`lit2d::shadows`).
    #[cfg(feature = "shadows2d")]
    shadows: wgpu::Texture,
    /// The lit quads' module (`lit2d::module`), once one was asked for.
    module: Option<wgpu::ShaderModule>,
}

impl Lit {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frost lights2d"),
            size: BLOCK_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        #[cfg(feature = "shadows2d")]
        let shadows = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("frost shadows2d"),
            size: wgpu::Extent3d { width: BINS as u32, height: SHADOWED2D as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Self {
            buffer,
            #[cfg(feature = "shadows2d")]
            shadows,
            module: None,
        }
    }
}

/// The quads' group 0: the camera for the vertex stage and the lights' block for the lit
/// fragments, in place of the camera's alone (`unlit`, let go).
pub(crate) fn uniform_layout(device: &wgpu::Device, unlit: wgpu::BindGroupLayout) -> wgpu::BindGroupLayout {
    drop(unlit);
    let entry = |binding, visibility| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("frost quad"),
        entries: &[
            entry(0, wgpu::ShaderStages::VERTEX),
            entry(1, wgpu::ShaderStages::FRAGMENT),
            #[cfg(feature = "shadows2d")]
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    })
}

/// A lit quad's instance: the quads' own, with the word after its picture's part read as
/// the whole number it is (the lights that reach it), not as how much it is added.
pub(crate) const INSTANCE: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: INSTANCE_BYTES as u64,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![
        0 => Float32x2,
        1 => Float32x2,
        2 => Float32,
        3 => Uint8x4,
        4 => Float32x4,
        5 => Uint32,
        14 => Uint32,
    ],
};

impl Wgpu {
    /// Binds a camera's buffer as group 0 of the quads, with the lights' block.
    pub(crate) fn lit_uniforms(&mut self, buffer: u32) -> u32 {
        let buffer = self.buffers[buffer as usize].as_ref().expect("a buffer this device made");
        #[cfg(feature = "shadows2d")]
        let shadows = self.lit.shadows.create_view(&wgpu::TextureViewDescriptor::default());
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frost quad"),
            layout: &self.uniform_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: self.lit.buffer.as_entire_binding() },
                #[cfg(feature = "shadows2d")]
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&shadows) },
            ],
        });
        put(&mut self.groups, group)
    }

    /// Writes the frame's lights' block, and the shadow maps' rows that follow it.
    pub(crate) fn write_lights(&mut self, bytes: &[u8]) {
        let (block, _rows) = bytes.split_at(bytes.len().min(BLOCK_BYTES));
        self.queue.write_buffer(&self.lit.buffer, 0, block);
        #[cfg(feature = "shadows2d")]
        self.write_shadows(_rows);
    }

    /// Writes the shadow maps' `rows`, as many whole ones as there are.
    #[cfg(feature = "shadows2d")]
    fn write_shadows(&mut self, rows: &[u8]) {
        let row = (BINS * 4) as u32;
        let count = (rows.len() as u32 / row).min(SHADOWED2D as u32);
        if count > 0 {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.lit.shadows,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &rows[..(count * row) as usize],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(count),
                },
                wgpu::Extent3d { width: BINS as u32, height: count, depth_or_array_layers: 1 },
            );
        }
    }

    /// How the lit quads (or, `pixel`, their pixel-perfect twin) are drawn, for a format: as
    /// the quads are, from the lit module, the word after the picture's part a whole number.
    pub(crate) fn lit_pipeline(&mut self, pixel: bool) -> super::later::Make {
        let device = &self.device;
        let module = self.lit.module.get_or_insert_with(|| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("frost lit quad"),
                source: wgpu::ShaderSource::Wgsl(crate::lit2d::module(crate::QUADS).into()),
            })
        });
        let (device, module, layout) = (self.device.clone(), module.clone(), self.pipeline_layout[0].clone());
        // The pixel-perfect twin's names only in a program that draws pixel-perfect.
        #[cfg(all(feature = "pixel", not(feature = "normals2d")))]
        let (vertex, fragment) =
            if pixel { ("lit_pixel_vertex", "lit_pixel_fragment") } else { ("lit_vertex", "lit_fragment") };
        #[cfg(not(any(feature = "pixel", feature = "normals2d")))]
        let (vertex, fragment, _) = ("lit_vertex", "lit_fragment", pixel);
        // With normal maps (`normals2d.wgsl`): the fragments that read them.
        #[cfg(all(feature = "pixel", feature = "normals2d"))]
        let (vertex, fragment) = if pixel {
            ("lit_pixel_vertex", "lit_pixel_normal_fragment")
        } else {
            ("lit_vertex", "lit_normal_fragment")
        };
        #[cfg(all(not(feature = "pixel"), feature = "normals2d"))]
        let (vertex, fragment, _) = ("lit_vertex", "lit_normal_fragment", pixel);
        Box::new(move |format| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("frost lit quad"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(INSTANCE)],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        // Premultiplied, as every quad (quad.wgsl).
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        })
    }
}
