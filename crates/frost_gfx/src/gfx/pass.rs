//! Recording one render pass, including an optional multisample resolve.
use super::*;

impl Wgpu {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_pass(
        &mut self,
        name: &str,
        into: Dest<'_, View>,
        depth: Option<(u32, bool)>,
        clear: Option<[f64; 4]>,
        commands: &[Command],
        (images, meshes, sets): crate::run::Things<'_, Self>,
        multisample: Option<(u32, bool)>,
    ) {
        let active = self.culler.as_ref().and_then(|c| c.active);
        let culled = active.is_some_and(|buffer| {
            commands.iter().any(|c| matches!(c, Command::MeshInstances(id, _) if *id == buffer))
        });
        let indirect = self.indirect.prepare(&self.device, &self.queue, commands, meshes, (culled, active));
        let mut argument = indirect.as_ref().map_or(0, |(_, first)| *first);
        let mut instances = None;
        // Each material's own pictures that a pipeline of this pass reads, made before the
        // pass, which holds them while it is recorded.
        let mut owned: Vec<(u32, wgpu::BindGroup)> = Vec::new();
        // And a flat mirror's target, which the pipelines that read it bind in their place.
        #[cfg(feature = "mirror")]
        let mut mirror = None;
        for command in commands {
            #[cfg(feature = "mirror")]
            if let Command::Mirror(target) = *command {
                mirror = self.mirror_group(target);
            }
            let Command::Pipeline(pipeline) = *command else { continue };
            if let Some(pictures) =
                self.owned.of(pipeline).filter(|_| owned.iter().all(|(p, _)| *p != pipeline))
            {
                owned.push((pipeline, self.material_group(images, pictures)));
            }
        }
        let (view, in_window) = match into {
            Dest::Frame(into) => (Some(&into.view), into.window),
            Dest::Target(target) => {
                (Some(&self.targets[target as usize].as_ref().expect("a target this device made").1), false)
            }
            Dest::Nothing => (None, false),
        };
        let mut encoder = self.encoder.take().unwrap_or_else(|| {
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default())
        });
        timing::Timer::wanted(&mut self.timer, &self.device, &self.queue);
        if let (true, Some((buffer, offset)), Some(culler)) = (culled, &indirect, &self.culler) {
            let bytes = commands.iter().filter(|c| matches!(c, Command::Mesh { .. })).count() as u64 * 20;
            let timed = self.timer.as_mut().and_then(|timer| timer.begin("cull.arguments"));
            let timestamps = timed.and_then(|(_, first)| {
                Some(wgpu::ComputePassTimestampWrites {
                    query_set: self.timer.as_ref()?.set(),
                    beginning_of_pass_write_index: Some(first),
                    end_of_pass_write_index: Some(first + 1),
                })
            });
            culler.arguments(&self.device, &mut encoder, buffer, *offset, bytes, timestamps);
        }
        let timed = self.timer.as_mut().and_then(|timer| timer.begin(name));
        // Colour, shadow and prepass work have separate triangle counters.
        let mut triangles = 0u64;
        {
            let load = match clear {
                Some(clear) => {
                    wgpu::LoadOp::Clear(wgpu::Color { r: clear[0], g: clear[1], b: clear[2], a: clear[3] })
                }
                None => wgpu::LoadOp::Load,
            };
            let colour = view.map(|view| wgpu::RenderPassColorAttachment {
                view: multisample
                    .map_or(view, |(at, _)| &self.targets[at as usize].as_ref().expect("MSAA target").1),
                depth_slice: None,
                resolve_target: multisample.map(|_| view),
                // Samples no later pass draws into are resolved and not written out.
                ops: wgpu::Operations {
                    load,
                    store: match multisample {
                        Some((_, false)) => wgpu::StoreOp::Discard,
                        _ => wgpu::StoreOp::Store,
                    },
                },
            });
            // A pass into depth alone has no colour attachment at all.
            let colours = match colour {
                Some(_) => std::slice::from_ref(&colour),
                None => &[],
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frost quads"),
                color_attachments: colours,
                depth_stencil_attachment: depth.map(|(target, first)| {
                    // A mask's stencil (`Format::Stencil`) starts at 0 and is not kept.
                    #[cfg(feature = "masks")]
                    if let Some(view) = self.targets[target as usize]
                        .as_ref()
                        .filter(|view| view.0.format() == wgpu::TextureFormat::Depth24PlusStencil8)
                    {
                        let none = wgpu::Operations {
                            load: wgpu::LoadOp::Clear(0.0),
                            store: wgpu::StoreOp::Discard,
                        };
                        let cut =
                            wgpu::Operations { load: wgpu::LoadOp::Clear(0), store: wgpu::StoreOp::Discard };
                        return wgpu::RenderPassDepthStencilAttachment {
                            view: &view.1,
                            depth_ops: Some(none),
                            stencil_ops: Some(cut),
                        };
                    }
                    wgpu::RenderPassDepthStencilAttachment {
                        view: &self.targets[target as usize].as_ref().expect("a target this device made").1,
                        // Reversed depth: far is 0.
                        depth_ops: Some(wgpu::Operations {
                            load: if first { wgpu::LoadOp::Clear(0.0) } else { wgpu::LoadOp::Load },
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }
                }),
                timestamp_writes: timed.and_then(|(_, first)| {
                    Some(wgpu::RenderPassTimestampWrites {
                        query_set: self.timer.as_ref()?.set(),
                        beginning_of_pass_write_index: Some(first),
                        end_of_pass_write_index: Some(first + 1),
                    })
                }),
                ..wgpu::RenderPassDescriptor::default()
            });
            // What each pipeline draws, so a frame with a first draw is known (`Gfx::drew_anew`).
            // On the web a pipeline may not be built yet: what it draws is left out of a
            // frame that is then not shown (`later.rs`).
            let (mut with, mut picture) = (None, 0);
            for command in commands {
                match *command {
                    Command::Pipeline(pipeline) => {
                        with = self.pipelines.get(pipeline).map(|(target, window)| {
                            let window = window.as_ref().filter(|_| in_window);
                            pass.set_pipeline(window.unwrap_or(target));
                            if let Some((_, group)) = owned.iter().find(|(made, _)| *made == pipeline) {
                                pass.set_bind_group(3, group, &[]);
                            }
                            #[cfg(feature = "mirror")]
                            if let Some(group) = mirror.as_ref().filter(|_| self.owned.mirror(pipeline)) {
                                pass.set_bind_group(3, group, &[]);
                            }
                            pipeline
                        });
                    }
                    Command::Uniforms(group) => {
                        pass.set_bind_group(0, self.groups[group as usize].as_ref(), &[]);
                        // No backdrop but a glass box's own (`Command::Picture`).
                        pass.set_bind_group(1, self.shelves.borrow().white.as_ref(), &[]);
                    }
                    Command::Effect(group) | Command::View(group) => {
                        pass.set_bind_group(0, self.groups[group as usize].as_ref(), &[])
                    }
                    Command::Image(0) => {
                        picture = 0;
                        pass.set_bind_group(2, self.white_quads.bound(false), &[]);
                    }
                    Command::Picture(group) => {
                        pass.set_bind_group(1, self.groups[group as usize].as_ref(), &[])
                    }
                    Command::Cookie(0) => pass.set_bind_group(2, &self.white, &[]),
                    Command::Image(image) if image & MIXED != 0 => {
                        // A set of shelves (`shelf::Seen`), each slot by its first picture.
                        picture = image;
                        let set = sets[(image & !(WRAPPED | MIXED)) as usize - 1];
                        let slots =
                            set.map(|first| first.checked_sub(1).and_then(|at| images[at as usize].shelf()));
                        let mut shelves = self.shelves.borrow_mut();
                        let group =
                            shelves.bound(&self.device, slots, image & WRAPPED != 0, &self.white_quads);
                        pass.set_bind_group(2, &group, &[]);
                    }
                    Command::Image(image) => {
                        picture = image;
                        let given = &images[(image & !WRAPPED) as usize - 1];
                        // A picture for meshes alone is on no shelf: the white pixel's.
                        let bound = given.bound(image & WRAPPED != 0).or(self.white_quads.bound(false));
                        pass.set_bind_group(2, bound, &[]);
                    }
                    Command::Cookie(image) => {
                        let plain = images[(image & !WRAPPED) as usize - 1].plain(
                            &self.device,
                            &self.queue,
                            &self.image_layout,
                        );
                        pass.set_bind_group(2, &plain.bindings[usize::from(image & WRAPPED != 0)], &[]);
                    }
                    Command::Instances(buffer, bytes) => {
                        if let Some(Some(buffer)) = self.buffers.get(buffer as usize) {
                            pass.set_vertex_buffer(0, buffer.slice(..bytes));
                        }
                    }
                    Command::Shapes(buffer, bytes) => {
                        if let Some(Some(buffer)) = self.buffers.get(buffer as usize) {
                            pass.set_vertex_buffer(1, buffer.slice(..bytes));
                        }
                    }
                    Command::Draw { .. } | Command::Mesh { .. } if with.is_none() => {
                        if matches!(command, Command::Mesh { .. }) {
                            argument += 20;
                        }
                    }
                    Command::Draw { vertices, first, count } => {
                        self.anew |=
                            with.is_some_and(|with| self.drawn.insert((with, Drew::Picture(picture))));
                        pass.draw(0..vertices, first..first + count);
                    }
                    Command::MeshInstances(buffer, bytes) => {
                        instances = Some((buffer, bytes));
                        if let Some(Some(buffer)) = self.buffers.get(buffer as usize) {
                            pass.set_vertex_buffer(1, buffer.slice(..bytes));
                        }
                    }
                    Command::Mesh { mesh, first, count, tile, outline, .. } => {
                        self.anew |= with.is_some_and(|with| self.drawn.insert((with, Drew::Mesh(mesh))));
                        if let Some(mesh) = meshes.get(mesh as usize) {
                            if indirect.is_some() {
                                if let Some((buffer, bytes)) = instances {
                                    let offset = u64::from(first) * crate::batch::MESH_INSTANCE_BYTES as u64;
                                    let buffer = self.buffers[buffer as usize].as_ref().expect("instances");
                                    pass.set_vertex_buffer(1, buffer.slice(offset..bytes));
                                }
                            }
                            triangles += mesh.draw(
                                &mut pass,
                                first..first + count,
                                (tile, outline),
                                indirect.as_ref().map(|(buffer, _)| (buffer, argument)),
                            );
                        }
                        argument += 20;
                    }
                    Command::Scissor([x, y, width, height]) => pass.set_scissor_rect(x, y, width, height),
                    #[cfg(feature = "masks")]
                    Command::Stencil(level) => pass.set_stencil_reference(level),
                    // Bound after each pipeline that reads it, above.
                    #[cfg(feature = "mirror")]
                    Command::Mirror(_) => {}
                    Command::Viewport { at, side } => {
                        let side = side as f32;
                        pass.set_viewport(at[0] as f32, at[1] as f32, side, side, 0.0, 1.0);
                    }
                }
            }
        }
        if triangles > 0 {
            let counter = if name == "depth.prepass" {
                "triangles.prepass"
            } else if view.is_some() {
                "triangles"
            } else {
                "triangles.shadow"
            };
            frost_profile::count(counter, triangles);
        }
        self.encoder = Some(encoder);
    }
}

#[cfg(feature = "mirror")]
impl Wgpu {
    /// A flat mirror's `target` as group 3, in a material's own pictures' layout: read
    /// through the effects' sampler, which is linear and held to the edges
    /// (`shaders/mirror.wgsl`). None for a target this device has not.
    fn mirror_group(&mut self, target: u32) -> Option<wgpu::BindGroup> {
        let parts = self.mesh_parts();
        let (layout, white) = (parts.material_layout.clone(), parts.white.clone());
        let (_, view) = self.targets.get(target as usize)?.as_ref()?;
        Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frost mirror"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&white) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.soft) },
            ],
        }))
    }
}
