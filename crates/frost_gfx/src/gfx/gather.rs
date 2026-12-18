//! The visible indices gather stable slots in a single GPU dispatch. CPU culling keeps
//! alpha ordering deterministic. The WebGL2 fallback coalesces device buffer copies.
use super::{Held, Wgpu};

#[derive(Debug)]
pub(super) struct Gather {
    pipeline: wgpu::ComputePipeline,
    indices: Option<wgpu::Buffer>,
    cursor: u64,
    bytes: Vec<u8>,
}
impl Gather {
    pub(super) fn new(device: &wgpu::Device) -> Option<Self> {
        if device.limits().max_storage_buffers_per_shader_stage < 3
            || device.limits().max_compute_workgroup_size_x < 64
        {
            return None;
        }
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("frost instance compaction"),
            source: wgpu::ShaderSource::Wgsl(crate::shipped::shipped!(include_str!("gather.wgsl")).into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("frost instance compaction"),
            layout: None,
            module: &shader,
            entry_point: Some("gather"),
            compilation_options: Default::default(),
            cache: None,
        });
        Some(Self { pipeline, indices: None, cursor: 0, bytes: Vec::new() })
    }
    pub(super) fn reset(&mut self) {
        self.cursor = 0;
    }
}
impl Drop for Gather {
    fn drop(&mut self) {
        if let Some(buffer) = &self.indices {
            Held::Buffer.take(buffer.size());
        }
    }
}
impl Wgpu {
    pub(super) fn gather_instances(&mut self, from: u32, to: u32, slots: &[usize]) -> bool {
        if slots.is_empty() {
            return true;
        }
        if contiguous(slots) {
            // A single buffer copy needs no index upload, dispatch or timed pass.
            return false;
        }
        let Some(gather) = &mut self.gather else {
            return false;
        };
        let source = self.buffers[from as usize].as_ref().expect("instance source");
        let dest = self.buffers[to as usize].as_ref().expect("instance destination");
        let limits = self.device.limits();
        if source.size().max(dest.size()) > limits.max_storage_buffer_binding_size
            || slots.len().div_ceil(64) > limits.max_compute_workgroups_per_dimension as usize
        {
            return false;
        }
        gather.bytes.clear();
        for &slot in slots {
            gather.bytes.extend_from_slice(&(slot as u32).to_le_bytes());
        }
        let align = u64::from(limits.min_storage_buffer_offset_alignment);
        let offset = gather.cursor.div_ceil(align) * align;
        let bytes = gather.bytes.len() as u64;
        let end = offset + bytes;
        if gather.indices.as_ref().is_none_or(|buffer| buffer.size() < end) {
            let size = end.max(4096).next_power_of_two();
            if let Some(buffer) = &gather.indices {
                Held::Buffer.take(buffer.size());
            }
            gather.indices = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frost visible indices"),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            Held::Buffer.add(size);
        }
        let indices = gather.indices.as_ref().expect("made above");
        self.queue.write_buffer(indices, offset, &gather.bytes);
        gather.cursor = end;
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frost visible slots"),
            layout: &gather.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: source.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: indices,
                        offset,
                        size: std::num::NonZeroU64::new(bytes),
                    }),
                },
                wgpu::BindGroupEntry { binding: 2, resource: dest.as_entire_binding() },
            ],
        });
        super::timing::Timer::wanted(&mut self.timer, &self.device, &self.queue);
        let timed = self.timer.as_mut().and_then(|timer| timer.begin("instance.compact"));
        let encoder =
            self.encoder.get_or_insert_with(|| self.device.create_command_encoder(&Default::default()));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("instance.compact"),
            timestamp_writes: timed.and_then(|(_, first)| {
                Some(wgpu::ComputePassTimestampWrites {
                    query_set: self.timer.as_ref()?.set(),
                    beginning_of_pass_write_index: Some(first),
                    end_of_pass_write_index: Some(first + 1),
                })
            }),
        });
        pass.set_pipeline(&gather.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(slots.len().div_ceil(64) as u32, 1, 1);
        frost_profile::count("mesh_visible_index_bytes", bytes);
        true
    }
}

fn contiguous(slots: &[usize]) -> bool {
    slots.windows(2).all(|pair| pair[0].checked_add(1) == Some(pair[1]))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_contiguous_selection_needs_no_compute_pass() {
        for slots in [&[][..], &[0], &[0, 1, 2], &[7, 8, 9]] {
            assert!(super::contiguous(slots));
        }
        for slots in [&[0, 2][..], &[2, 1], &[1, 1], &[usize::MAX, 0]] {
            assert!(!super::contiguous(slots));
        }
    }

    #[test]
    fn compaction_shader_validates_without_a_device_and_matches_instance_stride() {
        assert_eq!(crate::batch::MESH_INSTANCE_BYTES, 32 * 4);
        let module = naga::front::wgsl::parse_str(include_str!("gather.wgsl")).unwrap();
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
            .validate(&module)
            .unwrap();
    }
}
