//! The graph device seam on wgpu.
use super::*;

impl Device for Wgpu {
    type View = View;
    type Image = Image;
    fn placed(image: &Image) -> (u32, u32, bool) {
        image.placed()
    }
    type Mesh = Mesh;
    fn window(view: &View) -> bool {
        view.window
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

    fn buffer(&mut self, bytes: u64, usage: BufferUse) -> u32 {
        // Gathering, patching and culling meshes' instances are 3D's ([`crate::Three`]).
        if crate::Three::new().is_some() && usage == BufferUse::MeshInstances && self.gather.is_none() {
            self.gather = gather::Gather::new(&self.device);
            self.patch = patch::Patch::new(&self.device);
            self.built += usize::from(self.patch.is_some());
            if self.indirect.supported {
                self.culler = cull::Culler::new(&self.device);
                self.built += usize::from(self.culler.is_some()) * 2;
            }
            self.built += usize::from(self.gather.is_some());
        }
        let usage = match usage {
            BufferUse::Instances => wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_SRC,
            BufferUse::MeshInstances => {
                wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::COPY_SRC
                    | if self.gather.is_some() {
                        wgpu::BufferUsages::STORAGE
                    } else {
                        wgpu::BufferUsages::empty()
                    }
            }
            BufferUse::Uniform => wgpu::BufferUsages::UNIFORM,
        } | wgpu::BufferUsages::COPY_DST;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frost buffer"),
            size: bytes,
            usage,
            mapped_at_creation: false,
        });
        Held::Buffer.add(bytes);
        put(&mut self.buffers, buffer)
    }

    fn write_at(&mut self, buffer: u32, offset: u64, bytes: &[u8]) {
        if let Some(Some(buffer)) = self.buffers.get(buffer as usize) {
            frost_profile::work("buffer_bytes", bytes.len() as u64);
            self.queue.write_buffer(buffer, offset, bytes);
        }
    }

    fn patch_instances(&mut self, buffer: u32, draws: (&[crate::MeshDraw], &[u32]), dirty: &[bool]) -> bool {
        self.patch_slots(buffer, draws, dirty)
    }

    fn compute_culling(&self) -> bool {
        self.culler.is_some()
    }
    fn cull(&mut self, from: u32, to: u32, plan: &crate::cull::Plan) -> bool {
        self.cull_instances(from, to, plan)
    }
    fn compact(&mut self, from: u32, to: u32, slots: &[usize]) {
        if let Some(culler) = &mut self.culler {
            culler.active = None;
        }
        if !self.gather_instances(from, to, slots) {
            crate::run::instances::copy_slots(self, from, to, slots);
        }
    }

    fn copy_buffer(&mut self, from: u32, to: u32, read: u64, write: u64, bytes: u64) {
        self.copy_instances(from, to, read, write, bytes);
    }

    fn gathers_by_copies(&self) -> bool {
        self.gather.is_none()
    }

    fn copy_packed(&mut self, to: u32, bytes: &[u8]) {
        self.copy_packed_instances(to, bytes);
    }

    fn free_buffer(&mut self, buffer: u32) {
        if let Some(slot) = self.buffers.get_mut(buffer as usize) {
            Held::Buffer.take(slot.take().map_or(0, |buffer| buffer.size()));
        }
    }
    #[cfg(not(feature = "lights2d"))]
    fn uniforms(&mut self, buffer: u32) -> u32 {
        let buffer = self.buffers[buffer as usize].as_ref().expect("a buffer this device made");
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frost quad"),
            layout: &self.uniform_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        put(&mut self.groups, group)
    }

    fn view(
        &mut self,
        buffer: u32,
        shadow: Option<u32>,
        spot: Option<u32>,
        atlas: Option<u32>,
        read: [Option<u32>; 2],
        joints: u32,
        data: crate::run::Read<'_>,
    ) -> u32 {
        let group = self.view_group(buffer, [shadow, spot, atlas], read, joints, data);
        put(&mut self.groups, group)
    }

    fn shadow_group(&mut self, buffer: u32, joints: u32) -> u32 {
        self.shadow_view_group(buffer, joints)
    }

    fn joints(&mut self, rows: u32) -> u32 {
        self.joints_picture(rows)
    }

    fn write_joints(&mut self, joints: u32, first: u32, bytes: &[u8]) {
        self.write_joints_picture(joints, first, bytes);
    }

    fn shadow_pipeline(
        &mut self,
        materials: &[MaterialSpec],
        material: u32,
        mode: crate::raster::Mode,
    ) -> Result<u32, GfxError> {
        let module = self.mesh_module(materials, material, mode, crate::graph::Lit::default())?;
        let (device, [_, _, layout, _]) = (self.device.clone(), self.mesh_layouts());
        // The far triangle (`kept.rs`) binds the view alone: it draws no part to paint.
        let layout = match material {
            crate::stage::FAR => device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("frost far"),
                bind_group_layouts: &[Some(&self.mesh_parts().shadow_layout)],
                immediate_size: 0,
            }),
            _ => layout,
        };
        self.built += 1;
        Ok(self.pipelines.ask(Box::new(move || {
            let shadow =
                module.drawn(|module| Self::shadow_pass_pipeline(&device, &layout, module, material));
            (shadow, None)
        })))
    }

    fn target(&mut self, format: Format, width: u32, height: u32, samples: u32, window: bool) -> u32 {
        // Every target is read: by a later pass, and copied out (the sun's shadow map, a
        // depth target, by a tool that asks how a pixel is lit).
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC;
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("frost graph target"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format: if window { self.window_format.unwrap_or(FORMAT) } else { texture_format(format) },
            // A multisampled target, and a mask's stencil, are only drawn into.
            usage: if samples > 1 || crate::masks::stencil(format) {
                wgpu::TextureUsages::RENDER_ATTACHMENT
            } else {
                usage
            },
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Held::Target.add(held::texture_bytes(&texture));
        put(&mut self.targets, (texture, view))
    }

    fn free_target(&mut self, target: u32) {
        if let Some(slot) = self.targets.get_mut(target as usize) {
            Held::Target.take(slot.take().map_or(0, |(texture, _)| held::texture_bytes(&texture)));
        }
    }

    fn effect(&mut self, reads: [u32; 3], uniforms: u32) -> u32 {
        let view = |at: u32| &self.targets[at as usize].as_ref().expect("a target this device made").1;
        let buffer = self.buffers[uniforms as usize].as_ref().expect("a buffer this device made");
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frost effect"),
            layout: &self.effect_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view(reads[0])),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(view(reads[1])),
                },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.soft) },
                wgpu::BindGroupEntry { binding: 3, resource: buffer.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(view(reads[2])),
                },
            ],
        });
        put(&mut self.groups, group)
    }

    fn picture(&mut self, target: u32) -> u32 {
        let view = &self.targets[target as usize].as_ref().expect("a target this device made").1;
        let group = self.shelves.borrow().backdrop(&self.device, view);
        put(&mut self.groups, group)
    }

    fn free_group(&mut self, group: u32) {
        if let Some(slot) = self.groups.get_mut(group as usize) {
            *slot = None;
        }
    }

    #[cfg(feature = "baked")]
    fn relight(&mut self, baked: &crate::Baked) {
        self.write_baked(baked);
    }

    fn pipeline(
        &mut self,
        kind: &PipelineKind,
        materials: &[MaterialSpec],
        effects: &[EffectSpec],
        mode: crate::raster::Mode,
    ) -> Result<u32, GfxError> {
        let made = self.make_pipeline(kind, materials, effects, mode)?;
        self.owned.made(made, kind, materials, effects);
        Ok(made)
    }

    fn own_pictures(&mut self, pictures: &crate::stage::OwnPictures) {
        self.owned.set(pictures);
    }

    fn pass(
        &mut self,
        name: &str,
        into: Dest<'_, View>,
        depth: Option<(u32, bool)>,
        clear: Option<[f64; 4]>,
        commands: &[Command],
        things: crate::run::Things<'_, Self>,
        multisample: Option<(u32, bool)>,
    ) {
        crate::run::tally(commands);
        #[cfg(not(target_family = "wasm"))]
        self.pipelines.settle();
        let prepassed = self.opaque_depth(depth, commands, things.1);
        let depth = depth.map(|(target, clear)| (target, clear && !prepassed));
        self.draw_pass(name, into, depth, clear, commands, things, multisample);
    }

    fn submit(&mut self) {
        if let Some(patch) = &mut self.patch {
            patch.reset();
        }
        self.indirect.reset();
        if let Some(culler) = &mut self.culler {
            culler.reset();
        }
        if let Some(gather) = &mut self.gather {
            gather.reset();
        }
        self.packed.reset();
        // What measuring the card costs the processor is a span of its own.
        let timing = |timer: &mut Option<timing::Timer>, work: &mut dyn FnMut(&mut timing::Timer)| {
            if let Some(timer) = timer {
                let _span = frost_profile::span("profile.gpu");
                work(timer);
            }
        };
        held::report();
        super::pour::frame();
        timing(&mut self.timer, &mut |timer| timer.collect(&self.device));
        if let Some(mut encoder) = self.encoder.take() {
            timing(&mut self.timer, &mut |timer| timer.resolve(&mut encoder));
            self.queue.submit([encoder.finish()]);
            timing(&mut self.timer, &mut |timer| timer.submitted(&self.queue));
        }
    }
    #[cfg(feature = "lights2d")]
    fn uniforms(&mut self, buffer: u32) -> u32 {
        self.lit_uniforms(buffer)
    }
    #[cfg(feature = "lights2d")]
    fn lights2d(&mut self, bytes: &[u8]) {
        self.write_lights(bytes);
    }
}
