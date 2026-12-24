//! Pipelines warmed with the frame graph and its material variants.
use super::*;
impl Wgpu {
    pub(super) fn make_pipeline(
        &mut self,
        kind: &PipelineKind,
        materials: &[MaterialSpec],
        effects: &[EffectSpec],
        mode: crate::raster::Mode,
    ) -> Result<u32, GfxError> {
        let format = kind.format();
        if mode.samples == 4
            && (!self.msaa[if format == Format::Rgba16Float { 1 } else { 0 }] || !self.msaa[2])
        {
            return Err(GfxError::Graph {
                reason: format!("this device cannot draw {format:?} with 4 samples; set render.msaa = 1"),
            });
        }
        if format == Format::Depth || (format == Format::Rgba16Float && !self.floats) {
            let reason = format!("this graphics device cannot draw into a {format:?} target, which {kind:?} asks for (float targets need renderable, filterable, blendable half-float support; use an 8-bit graph on this device)");
            return Err(GfxError::Graph { reason });
        }
        // A material's or an effect's module may be the game's: checked here, refused at its file and line.
        let module = match kind {
            // The depth reset before a view model has a module of its own (`reset.wgsl`).
            PipelineKind::Meshes(..) | PipelineKind::Distance(..) if mode.reset => None,
            PipelineKind::Meshes(_, _, material, lit) => {
                Some(self.mesh_module(materials, *material, mode, *lit)?)
            }
            PipelineKind::Distance(_, _, material) => {
                Some(self.mesh_module(materials, *material, mode, crate::graph::Lit::default())?)
            }
            PipelineKind::Specks(..) => {
                Some(self.mesh_module(materials, 0, mode, crate::graph::Lit::default())?)
            }
            PipelineKind::Effect(..) | PipelineKind::Sprite(..) | PipelineKind::Ring(_) => {
                Some(self.one_module(kind, materials, effects)?)
            }
            _ => None,
        };
        let device = self.device.clone();
        let make: later::Make = match (kind, module.clone()) {
            #[cfg(feature = "lights2d")]
            (PipelineKind::Lit(_, pixel), _) => self.lit_pipeline(*pixel),
            (PipelineKind::Meshes(..) | PipelineKind::Distance(..), _) if mode.reset => {
                // A view model is a 3D game's, which a program without 3D has none of ([`crate::Three`]).
                if crate::Three::new().is_none() {
                    return Err(GfxError::Graph {
                        reason: "a view model is 3D, and this program has none".to_owned(),
                    });
                }
                let shader =
                    self.module("frost depth reset", crate::stage::RESET.to_owned()).map_err(|error| {
                        GfxError::Graph { reason: format!("the depth reset's shader: {error}") }
                    })?;
                // It binds nothing: what the meshes bound stays bound for the draws after it.
                let layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("frost depth reset"),
                    bind_group_layouts: &[],
                    immediate_size: 0,
                });
                Box::new(move |format| Self::reset_pipeline(&device, &layout, &shader, format, mode))
            }
            (PipelineKind::Meshes(_, depth, material, _), Some(module)) => {
                let [plain, _, _, pictured] = self.layouts_for(mode);
                let layout =
                    if crate::stage::pictured(kind, materials, effects).is_some() { pictured } else { plain };
                let (depth, material) = (*depth, *material);
                Box::new(move |format| {
                    module.drawn(|module| {
                        Self::mesh_pipeline(
                            &device,
                            &layout,
                            format,
                            depth,
                            module,
                            material,
                            Drawn::Lit,
                            mode,
                        )
                    })
                })
            }
            (PipelineKind::Distance(_, depth, material), Some(module)) => {
                let [plain, _, _, pictured] = self.layouts_for(mode);
                let layout =
                    if crate::stage::pictured(kind, materials, effects).is_some() { pictured } else { plain };
                let (depth, material) = (*depth, *material);
                Box::new(move |format| {
                    module.drawn(|module| {
                        let drawn = Drawn::Distance;
                        Self::mesh_pipeline(&device, &layout, format, depth, module, material, drawn, mode)
                    })
                })
            }
            (PipelineKind::Specks(_, depth), Some(module)) => {
                let ([layout, ..], depth) = (self.layouts_for(mode), *depth);
                Box::new(move |format| {
                    Self::mesh_pipeline(&device, &layout, format, depth, &module, 0, Drawn::Specks, mode)
                })
            }
            // Quads, shapes, and with `pixel` or `masks` their pixel and masked twins.
            _ if crate::batch::of_quads(kind) => {
                let which = crate::batch::quads_kind(kind);
                let layout = self.pipeline_layout[usize::from(which & 15 == 3)].clone();
                let shader = self.shader.clone();
                Box::new(move |format| Self::quads(&device, &layout, &shader, format, which))
            }
            (PipelineKind::Sprite(..), Some(module)) => {
                let layout = self.sprite_layout(crate::stage::pictured(kind, materials, effects).is_some());
                Box::new(move |format| {
                    module.drawn(|module| Self::sprite_pipeline(&device, &layout, module, format))
                })
            }
            (PipelineKind::Effect(..) | PipelineKind::Ring(_), Some(module)) => {
                let layout =
                    self.effect_layout_for(crate::stage::pictured(kind, materials, effects).is_some());
                // A ring is laid over its target, premultiplied; an effect writes it whole.
                let over = matches!(kind, PipelineKind::Ring(_));
                Box::new(move |format| {
                    module.drawn(|module| Self::effect_pipeline(&device, &layout, module, format, over))
                })
            }
            (&PipelineKind::Sky(_, depth), _) => {
                // A program without 3D has no sky ([`crate::Three`]).
                if crate::Three::new().is_none() {
                    return Err(GfxError::Graph {
                        reason: "a sky is 3D, and this program has none".to_owned(),
                    });
                }
                let [_, layout, ..] = self.layouts_for(mode);
                let shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("frost sky"),
                    source: wgpu::ShaderSource::Wgsl(crate::stage::sky(mode).into()),
                });
                Box::new(move |format| Self::sky_pipeline(&device, &layout, &shader, format, depth, mode))
            }
            _ => unreachable!("made above"),
        };
        // An 8-bit pass may draw into the frame, which in a window is the window's format.
        // (The meshes' distance never: it is read, not shown.)
        let window = match (format, self.window_format) {
            (Format::Rgba8, Some(window)) if !matches!(kind, PipelineKind::Distance(..)) => Some(window),
            _ => None,
        };
        let target = texture_format(format);
        // The lit pipeline's twin that writes depth alone, of the same module.
        let twin = match (kind, &module) {
            (PipelineKind::Meshes(_, true, 0, _), Some(module))
                if !mode.over && !mode.coverage && !mode.mask =>
            {
                let (device, [layout, ..], module) =
                    (self.device.clone(), self.layouts_for(mode), module.clone());
                Some(move || {
                    (
                        Self::mesh_pipeline(&device, &layout, target, true, &module, 0, Drawn::Depth, mode),
                        None,
                    )
                })
            }
            _ => None,
        };
        self.built += 1 + usize::from(window.is_some());
        let id = self.pipelines.ask(Box::new(move || (make(target), window.map(&make))));
        if let Some(twin) = twin {
            self.built += 1;
            let twin = self.pipelines.ask(Box::new(twin));
            self.prepass.twins.insert(id, twin);
        }
        Ok(id)
    }
}

impl Wgpu {
    /// The mesh pipelines' layouts for a pipeline of `mode` ([`Wgpu::mesh_layouts`]): over the
    /// view with the grid of a game with baked light, in a program with it (`gfx/baked.rs`).
    /// Always inlined, so a program without it calls [`Wgpu::mesh_layouts`] where it did.
    #[inline(always)]
    fn layouts_for(&mut self, mode: crate::raster::Mode) -> [wgpu::PipelineLayout; 4] {
        #[cfg(feature = "baked")]
        if mode.baked {
            return self.baked_layouts();
        }
        let _ = mode;
        self.mesh_layouts()
    }
}
