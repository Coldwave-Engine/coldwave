//! Compute frustum selection and indirect counts. Upload arenas are disjoint until
//! submission; GPU-written counts are reused only between ordered render passes.
use super::{Held, Wgpu};

#[derive(Debug)]
pub(super) struct Culler {
    pipeline: wgpu::ComputePipeline,
    arguments: wgpu::ComputePipeline,
    inputs: Vec<Input>,
    counts: Option<wgpu::Buffer>,
    cursor: usize,
    count: u64,
    pub(super) active: Option<u32>,
}
impl Drop for Culler {
    fn drop(&mut self) {
        if let Some(b) = &self.counts {
            Held::Buffer.take(b.size());
        }
    }
}
impl Culler {
    pub(super) fn new(device: &wgpu::Device) -> Option<Self> {
        let limits = device.limits();
        if limits.max_storage_buffers_per_shader_stage < 4 || limits.max_compute_workgroup_size_x < 64 {
            return None;
        }
        let make = |source: &'static str, entry| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(entry),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Some(Self {
            pipeline: make(crate::cull::SHADER, "cull"),
            arguments: make(crate::cull::ARGUMENTS, "arguments"),
            inputs: Vec::new(),
            counts: None,
            cursor: 0,
            count: 0,
            active: None,
        })
    }
    pub(super) fn reset(&mut self) {
        self.cursor = 0;
        self.active = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn arguments(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        buffer: &wgpu::Buffer,
        offset: u64,
        bytes: u64,
        timestamps: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) {
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frost culled arguments"),
            layout: &self.arguments.get_bind_group_layout(0),
            entries: &[
                entry(0, self.counts.as_ref().expect("culled counts"), 0, self.count * 4),
                entry(1, buffer, offset, bytes),
            ],
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("cull.arguments"),
            timestamp_writes: timestamps,
        });
        pass.set_pipeline(&self.arguments);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups((bytes / 20).div_ceil(64) as u32, 1, 1);
    }
}
fn entry(binding: u32, buffer: &wgpu::Buffer, offset: u64, bytes: u64) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer,
            offset,
            size: std::num::NonZeroU64::new(bytes),
        }),
    }
}
fn grow(device: &wgpu::Device, buffer: &mut Option<wgpu::Buffer>, bytes: u64) {
    if buffer.as_ref().is_some_and(|b| b.size() >= bytes) {
        return;
    }
    if let Some(b) = buffer {
        Held::Buffer.take(b.size());
    }
    let size = bytes.max(4096).next_power_of_two();
    *buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("frost culling"),
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    }));
    Held::Buffer.add(size);
}
impl Wgpu {
    pub(super) fn cull_instances(&mut self, from: u32, to: u32, plan: &crate::cull::Plan) -> bool {
        let Some(culler) = &mut self.culler else {
            return false;
        };
        culler.active = None;
        let source = self.buffers[from as usize].as_ref().expect("cull source");
        let dest = self.buffers[to as usize].as_ref().expect("cull destination");
        let limits = self.device.limits();
        if plan.count == 0
            || plan.runs == 0
            || plan.runs > limits.max_compute_workgroups_per_dimension
            || source.size().max(dest.size()).max(plan.bytes.len() as u64)
                > limits.max_storage_buffer_binding_size
        {
            return false;
        }
        let bytes = plan.bytes.len() as u64;
        culler.inputs.resize_with(culler.inputs.len().max(culler.cursor + 1), Input::default);
        let input = &mut culler.inputs[culler.cursor];
        let replaced = input.buffer.as_ref().is_none_or(|b| b.size() < bytes);
        grow(&self.device, &mut input.buffer, bytes);
        grow(&self.device, &mut culler.counts, u64::from(plan.count) * 4);
        let buffer = input.buffer.as_ref().expect("made above");
        let counts = culler.counts.as_ref().expect("made above");
        let uploaded = input.upload.write(&plan.bytes, replaced, |offset, bytes| {
            self.queue.write_buffer(buffer, offset, bytes);
        });
        let stale = input.group.as_ref().is_none_or(|(old_source, old_dest, old_counts, size, _)| {
            old_source != source || old_dest != dest || old_counts != counts || *size != bytes
        });
        if replaced || stale {
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("frost frustum"),
                layout: &culler.pipeline.get_bind_group_layout(0),
                entries: &[
                    entry(0, buffer, 0, bytes),
                    entry(1, source, 0, source.size()),
                    entry(2, dest, 0, dest.size()),
                    entry(3, counts, 0, counts.size()),
                ],
            });
            input.group = Some((source.clone(), dest.clone(), counts.clone(), bytes, group));
        }
        let group = &input.group.as_ref().expect("made above").4;
        super::timing::Timer::wanted(&mut self.timer, &self.device, &self.queue);
        let timed = self.timer.as_mut().and_then(|timer| timer.begin("frustum.cull"));
        let encoder =
            self.encoder.get_or_insert_with(|| self.device.create_command_encoder(&Default::default()));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("frustum.cull"),
            timestamp_writes: timed.and_then(|(_, first)| {
                Some(wgpu::ComputePassTimestampWrites {
                    query_set: self.timer.as_ref()?.set(),
                    beginning_of_pass_write_index: Some(first),
                    end_of_pass_write_index: Some(first + 1),
                })
            }),
        });
        pass.set_pipeline(&culler.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.dispatch_workgroups(plan.runs, 1, 1);
        culler.cursor += 1;
        culler.count = u64::from(plan.count);
        culler.active = Some(to);
        frost_profile::count("mesh_cull_bytes", uploaded);
        frost_profile::count("mesh_cull_candidates", u64::from(plan.count));
        true
    }
}

// Each invocation has its own persistent input: queue writes happen before all
// encoded passes, so two views must never overwrite one another's input.
#[derive(Debug, Default)]
struct Input {
    buffer: Option<wgpu::Buffer>,
    upload: upload::Upload,
    group: Option<(wgpu::Buffer, wgpu::Buffer, wgpu::Buffer, u64, wgpu::BindGroup)>,
}
impl Drop for Input {
    fn drop(&mut self) {
        if let Some(buffer) = &self.buffer {
            Held::Buffer.take(buffer.size());
        }
    }
}
#[cfg(test)]
mod tests;
mod upload;
