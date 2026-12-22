//! Live light on the card on wgpu (`relight.rs`, `relight.wgsl`): the scene's words held
//! while the job's `Arc` is the same, the grid the device keeps, and one compute pass a frame,
//! timed as `relight`, that traces and settles each step of the job in turn into the grid's
//! own texture, handed to the device before the frame's passes that read it. WebGL2 has no compute: [`Wgpu::relights`] says no and the processor traces.

use std::sync::Arc;

use super::{Held, Wgpu};
use crate::relight::{bytes as words, Relit, PROBE};

/// What the device keeps for live light on the card.
#[derive(Debug)]
pub(crate) struct Relighter {
    layout: wgpu::BindGroupLayout,
    trace: wgpu::ComputePipeline,
    settle: wgpu::ComputePipeline,
    /// The scene's words as uploaded, and the buffer holding them.
    scene: Option<(Arc<Vec<u32>>, wgpu::Buffer)>,
    frame: Option<wgpu::Buffer>,
    steps: Option<wgpu::Buffer>,
    traced: Option<wgpu::Buffer>,
    /// The grid, and the start it was made at.
    grid: Option<(u32, wgpu::Buffer)>,
}

/// A buffer of at least `bytes` in `slot`, made larger (twice what is asked) when it is not.
fn grown(device: &wgpu::Device, slot: &mut Option<wgpu::Buffer>, bytes: u64, usage: wgpu::BufferUsages) {
    if slot.as_ref().is_some_and(|buffer| buffer.size() >= bytes) {
        return;
    }
    if let Some(old) = slot.take() {
        Held::Buffer.take(old.size());
    }
    let size = (bytes * 2).max(256);
    Held::Buffer.add(size);
    *slot = Some(device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("frost relight"),
        size,
        usage,
        mapped_at_creation: false,
    }));
}

fn whole(binding: u32, buffer: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: buffer.as_entire_binding() }
}

impl Relighter {
    fn new(device: &wgpu::Device) -> Self {
        let storage = |binding, read_only| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frost relight"),
            entries: &[
                storage(0, true),
                storage(1, true),
                storage(2, true),
                storage(3, false),
                storage(4, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba16Float,
                        view_dimension: wgpu::TextureViewDimension::D3,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("frost relight"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("frost relight"),
            source: wgpu::ShaderSource::Wgsl(crate::relight::SHADER.into()),
        });
        let make = |entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            trace: make("trace"),
            settle: make("settle"),
            layout,
            scene: None,
            frame: None,
            steps: None,
            traced: None,
            grid: None,
        }
    }
}

impl Wgpu {
    /// Whether this device traces live light itself: it has compute and can write the
    /// grid's texture from it (not WebGL2), and `FROST_LIVE_ON_PROCESSOR=1` does not ask
    /// for the processor's path, as WebGL2 draws it: what the web test of live light holds
    /// WebGL2's picture to. For tests alone; a game never needs it.
    pub(crate) fn relights(&self) -> bool {
        static PROCESSOR: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
            std::env::var_os("FROST_LIVE_ON_PROCESSOR").is_some_and(|on| on == "1")
        });
        let limits = self.device.limits();
        !*PROCESSOR
            && limits.max_storage_buffers_per_shader_stage >= 5
            && limits.max_storage_textures_per_shader_stage >= 1
            && limits.max_compute_workgroup_size_x >= 256
            && limits.max_compute_invocations_per_workgroup >= 256
    }

    /// Records `job` before the frame's passes: each of its steps traced and settled, in
    /// order, into the grid and its texture. False where the device cannot.
    pub(crate) fn relight(&mut self, job: &Relit) -> bool {
        if !self.relights() || job.frame.is_empty() {
            return false;
        }
        let _span = frost_profile::span("render.relight.card");
        let started = self.relighter.as_ref().and_then(|r| r.grid.as_ref()).map(|(start, _)| *start);
        // The texture holds the bake, put back when the light starts again.
        if started != Some(job.start) {
            self.write_baked(&job.first);
            if let Some((_, texture)) = &self.baked {
                let bytes = job.first.shared();
                self.write_texels(texture, job.first.size(), &bytes);
            }
        } else {
            self.write_baked(&job.first);
        }
        let Some(texture) = self.baked.as_ref().map(|(_, texture)| texture.clone()) else { return false };
        let [width, height, _] = job.first.size();
        for (z, slice) in &job.mirrors {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: *z },
                    aspect: wgpu::TextureAspect::All,
                },
                slice,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 8),
                    rows_per_image: Some(height),
                },
                wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            );
        }
        let device = self.device.clone();
        let relighter = self.relighter.get_or_insert_with(|| Relighter::new(&device));
        let storage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        if !relighter.scene.as_ref().is_some_and(|(kept, _)| Arc::ptr_eq(kept, &job.scene)) {
            if let Some((_, old)) = relighter.scene.take() {
                Held::Buffer.take(old.size());
            }
            let bytes = words(&job.scene);
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frost relight scene"),
                size: (bytes.len() as u64).max(16),
                usage: storage,
                mapped_at_creation: false,
            });
            Held::Buffer.add(buffer.size());
            self.queue.write_buffer(&buffer, 0, &bytes);
            relighter.scene = Some((Arc::clone(&job.scene), buffer));
        }
        if started != Some(job.start) {
            let first = job.first_grid();
            let bytes: Vec<u8> = first.iter().flat_map(|v| v.to_le_bytes()).collect();
            if let Some((_, old)) = relighter.grid.take() {
                Held::Buffer.take(old.size());
            }
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frost relight grid"),
                size: (bytes.len() as u64).max(16),
                usage: storage | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            Held::Buffer.add(buffer.size());
            self.queue.write_buffer(&buffer, 0, &bytes);
            relighter.grid = Some((job.start, buffer));
        }
        let frame = words(&job.frame);
        grown(&device, &mut relighter.frame, frame.len() as u64, storage);
        self.queue.write_buffer(relighter.frame.as_ref().expect("grown"), 0, &frame);
        let align = u64::from(device.limits().min_storage_buffer_offset_alignment);
        let (all, at) = crate::relight::laid(&job.steps, align);
        grown(&device, &mut relighter.steps, all.len() as u64, storage);
        self.queue.write_buffer(relighter.steps.as_ref().expect("grown"), 0, &all);
        let most = at.iter().map(|(_, _, count)| *count as u64).max().unwrap_or(0);
        grown(&device, &mut relighter.traced, (most * PROBE as u64 * 4).max(16), storage);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let groups: Vec<wgpu::BindGroup> = at
            .iter()
            .map(|&(offset, size, _)| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("frost relight"),
                    layout: &relighter.layout,
                    entries: &[
                        whole(0, &relighter.scene.as_ref().expect("made").1),
                        whole(1, relighter.frame.as_ref().expect("grown")),
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: relighter.steps.as_ref().expect("grown"),
                                offset,
                                size: wgpu::BufferSize::new(size),
                            }),
                        },
                        whole(3, &relighter.grid.as_ref().expect("made").1),
                        whole(4, relighter.traced.as_ref().expect("grown")),
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                    ],
                })
            })
            .collect();
        super::timing::Timer::wanted(&mut self.timer, &self.device, &self.queue);
        let timed = self.timer.as_mut().and_then(|timer| timer.begin("relight"));
        // Its own commands, handed over now: the words written above are this job's, and the
        // next job's writes are not seen by these.
        let mut encoder = device.create_command_encoder(&Default::default());
        let relighter = self.relighter.as_ref().expect("made above");
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("relight"),
            timestamp_writes: timed.and_then(|(_, first)| {
                Some(wgpu::ComputePassTimestampWrites {
                    query_set: self.timer.as_ref()?.set(),
                    beginning_of_pass_write_index: Some(first),
                    end_of_pass_write_index: Some(first + 1),
                })
            }),
        });
        for (group, &(_, _, count)) in groups.iter().zip(&at) {
            pass.set_bind_group(0, group, &[]);
            if count > 0 {
                pass.set_pipeline(&relighter.trace);
                pass.dispatch_workgroups(count, 1, 1);
            }
            pass.set_pipeline(&relighter.settle);
            pass.dispatch_workgroups(1, 1, 1);
        }
        drop(pass);
        self.queue.submit([encoder.finish()]);
        true
    }

    /// The grid as the card keeps it now, twenty floats a probe: waits for what was handed
    /// to the device. None before any live light on the card.
    pub(crate) fn relit_grid(&mut self) -> Option<Vec<f32>> {
        let (_, grid) = self.relighter.as_ref()?.grid.as_ref()?;
        let size = grid.size();
        let read = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frost relight read"),
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder =
            self.encoder.take().unwrap_or_else(|| self.device.create_command_encoder(&Default::default()));
        encoder.copy_buffer_to_buffer(grid, 0, &read, 0, size);
        self.queue.submit([encoder.finish()]);
        let (sender, mapped) = std::sync::mpsc::channel();
        read.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = sender.send(result);
        });
        self.device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        mapped.recv().ok()?.ok()?;
        let floats = {
            let view = read.get_mapped_range(..).ok()?;
            view.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()
        };
        read.unmap();
        Some(floats)
    }
}

impl super::Gfx {
    /// Whether this device traces live light itself (`[render.baked] live`): it has compute
    /// (not WebGL2). Where it does not, the processor traces and the grid is uploaded.
    pub fn relights(&self) -> bool {
        self.wgpu.relights()
    }

    /// Records `job`'s steps of live light, traced and settled into the grid's texture before
    /// the next frame's passes read it. False where the device cannot ([`Self::relights`]).
    pub fn relight(&mut self, job: &crate::Relit) -> bool {
        self.wgpu.relight(job)
    }

    /// The grid the card keeps for live light, twenty floats a probe as
    /// [`crate::Relit::first_grid`] lays them out, once what was handed to the device is
    /// done: what tests and a tool read back. None before any.
    pub fn relit_grid(&mut self) -> Option<Vec<f32>> {
        self.wgpu.relit_grid()
    }
}
