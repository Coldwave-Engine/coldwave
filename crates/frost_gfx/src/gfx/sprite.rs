//! A material's sprites (`sprite.wgsl`): quads drawn through a material's `fragment`, made as
//! the graph is made ready, one pipeline for each pipeline of quads and material.
use super::*;

impl Wgpu {
    /// The module of a pipeline of one function ([`crate::stage::one_function`]). One the device
    /// refuses is said of the game's own file and line; a page's goes on without the function.
    pub(super) fn one_module(
        &mut self,
        kind: &PipelineKind,
        materials: &[MaterialSpec],
        effects: &[EffectSpec],
    ) -> Result<super::modules::Module, GfxError> {
        let label = if matches!(kind, PipelineKind::Sprite(..)) { "frost sprite" } else { "frost effect" };
        let wgsl = crate::stage::one_function(kind, materials, effects).unwrap_or_else(|| Err(String::new()));
        let wgsl = wgsl.map_err(|reason| GfxError::Graph { reason })?;
        #[cfg(target_family = "wasm")]
        if let Some(stage) = crate::whose::function(kind, materials, effects) {
            let (then, plain) = crate::whose::plain_function(kind, &wgsl, stage);
            // What WebGL2 has not is said now, before anything is drawn with it.
            let (wgsl, whose) = match crate::whose::lacks_said(std::iter::once(stage), then) {
                true => (plain.clone(), String::new()),
                false => (wgsl, crate::whose::of_function(Some(stage))),
            };
            return Ok(self.module_later(label, wgsl, whose, (then, move || plain.clone())));
        }
        self.module(label, wgsl).map_err(|error| GfxError::Graph {
            reason: crate::stage::one_refused(kind, materials, effects, &error),
        })
    }

    /// The layout of a material's sprites: the quads' groups, and with `pictured` the
    /// material's own pictures as group 3, as a mesh's material has them.
    pub(super) fn sprite_layout(&mut self, pictured: bool) -> wgpu::PipelineLayout {
        if !pictured {
            return self.pipeline_layout[0].clone();
        }
        let material = self.mesh_parts().material.layout.clone();
        let shelves = self.shelves.borrow();
        self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("frost sprite with pictures"),
            bind_group_layouts: &[
                Some(&self.uniform_layout),
                Some(&shelves.backdrops),
                Some(&shelves.layout),
                Some(&material),
            ],
            immediate_size: 0,
        })
    }

    /// The pipeline of a material's sprites into `format`: both of the quads' buffers, blended
    /// as the plain quads are.
    pub(super) fn sprite_pipeline(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        shader: &wgpu::ShaderModule,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        let buffers = QUAD_BUFFERS.map(Some);
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("frost sprite"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("sprite_vertex"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("sprite_fragment"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}
