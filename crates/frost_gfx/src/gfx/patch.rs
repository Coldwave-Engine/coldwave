//! A sparse instance upload is one transfer and one dispatch, rather than thousands
//! of staging buffers and blits. The destination keeps every unchanged slot intact.
use super::{Held, Wgpu};
use crate::{
    batch::{pack_mesh, MESH_INSTANCE_BYTES},
    split, MeshDraw,
};

/// Fewer draws than this a part are not worth a thread to pack.
const LEAST: usize = 4_096;

#[derive(Debug)]
pub(super) struct Patch {
    pipeline: wgpu::ComputePipeline,
    inputs: Vec<Input>,
    cursor: usize,
    slots: Vec<u32>,
    head: Vec<u8>,
}
#[derive(Debug, Default)]
struct Input {
    buffer: Option<wgpu::Buffer>,
    group: Option<(wgpu::Buffer, wgpu::BindGroup)>,
}
impl Drop for Input {
    fn drop(&mut self) {
        if let Some(buffer) = &self.buffer {
            Held::Buffer.take(buffer.size());
        }
    }
}
impl Patch {
    pub(super) fn new(device: &wgpu::Device) -> Option<Self> {
        if device.limits().max_storage_buffers_per_shader_stage < 3
            || device.limits().max_compute_workgroup_size_x < 64
        {
            return None;
        }
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("frost sparse instances"),
            source: wgpu::ShaderSource::Wgsl(crate::shipped::shipped!(include_str!("patch.wgsl")).into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("frost sparse instances"),
            layout: None,
            module: &shader,
            entry_point: Some("scatter"),
            compilation_options: Default::default(),
            cache: None,
        });
        Some(Self { pipeline, inputs: Vec::new(), cursor: 0, slots: Vec::new(), head: Vec::new() })
    }
    pub(super) fn reset(&mut self) {
        self.cursor = 0;
    }
}
impl Wgpu {
    pub(super) fn patch_slots(
        &mut self,
        to: u32,
        (draws, moved): (&[MeshDraw], &[u32]),
        dirty: &[bool],
    ) -> bool {
        let Some(patch) = &mut self.patch else { return false };
        let dest = self.buffers[to as usize].as_ref().expect("instance destination");
        patch.slots.clear();
        patch.slots.extend((0u32..).zip(dirty).filter(|(_, dirty)| **dirty).map(|(slot, _)| slot));
        let count = patch.slots.len();
        let bytes = (4 + count * (4 + MESH_INSTANCE_BYTES)) as u64;
        let limits = self.device.limits();
        if bytes.max(dest.size()) > limits.max_storage_buffer_binding_size
            || count.div_ceil(64) > limits.max_compute_workgroups_per_dimension as usize
        {
            return false;
        }
        if count == 0 {
            return true;
        }
        patch.head.clear();
        patch.head.extend_from_slice(&(count as u32).to_le_bytes());
        patch.head.extend(patch.slots.iter().flat_map(|slot| slot.to_le_bytes()));
        patch.inputs.resize_with(patch.inputs.len().max(patch.cursor + 1), Input::default);
        let input = &mut patch.inputs[patch.cursor];
        if input.buffer.as_ref().is_none_or(|b| b.size() < bytes) {
            let size = bytes.max(4096).next_power_of_two();
            if let Some(b) = &input.buffer {
                Held::Buffer.take(b.size());
            }
            input.buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frost sparse updates"),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            Held::Buffer.add(size);
            input.group = None;
        }
        let buffer = input.buffer.as_ref().expect("made above");
        // Each draw is packed once, where the device takes it from: no copy of a copy, and
        // the fresh memory's first touch is shared among the parts.
        let room = wgpu::BufferSize::new(bytes).expect("a count and a draw");
        let Some(mut staging) = self.queue.write_buffer_with(buffer, 0, room) else { return false };
        let (mut head, rest) = staging.slice(..).split_at(patch.head.len());
        head.copy_from_slice(&patch.head);
        // Each part's draws with the places they go to, which it may write from its thread.
        let mut places = rest.into_chunks::<MESH_INSTANCE_BYTES>().0.into_iter();
        let size = split::size(count, split::parts(count, LEAST));
        let work = patch.slots.chunks(size);
        let work = work.map(|slots| (slots, places.by_ref().take(slots.len()).collect::<Vec<_>>()));
        split::each(work, |(slots, places)| {
            for (&slot, place) in slots.iter().zip(places) {
                let moved = moved.get(slot as usize).copied().unwrap_or(0);
                place.write(pack_mesh(&draws[slot as usize], moved));
            }
        });
        drop(staging);
        if input.group.as_ref().is_none_or(|(old, _)| old != dest) {
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("frost sparse updates"),
                layout: &patch.pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: dest.as_entire_binding() },
                ],
            });
            input.group = Some((dest.clone(), group));
        }
        let encoder =
            self.encoder.get_or_insert_with(|| self.device.create_command_encoder(&Default::default()));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("instance.patch"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&patch.pipeline);
        pass.set_bind_group(0, &input.group.as_ref().expect("made above").1, &[]);
        pass.dispatch_workgroups(count.div_ceil(64) as u32, 1, 1);
        patch.cursor += 1;
        frost_profile::count("mesh_instance_bytes", bytes);
        frost_profile::count("mesh_instance_writes", 1);
        true
    }
}

#[cfg(test)]
mod tests;
