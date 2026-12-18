//! Scattered slots on a device with no compute (WebGL2): packed by the caller and carried
//! in one write and one copy, where a copy a run was thousands of calls a frame. The copy
//! is in the encoder, so it lies between the passes as each run's copy did.
use super::{Held, Wgpu};

#[derive(Debug, Default)]
pub(super) struct Packed {
    buffer: Option<wgpu::Buffer>,
    cursor: u64,
}
impl Packed {
    pub(super) fn reset(&mut self) {
        self.cursor = 0;
    }
}
impl Drop for Packed {
    fn drop(&mut self) {
        if let Some(buffer) = &self.buffer {
            Held::Buffer.take(buffer.size());
        }
    }
}
impl Wgpu {
    pub(super) fn copy_packed_instances(&mut self, to: u32, bytes: &[u8]) {
        let packed = &mut self.packed;
        let long = bytes.len() as u64;
        if long == 0 {
            return;
        }
        // Each selection of a frame has a stretch of its own: all are written before any
        // is copied.
        if packed.buffer.as_ref().is_none_or(|buffer| buffer.size() < packed.cursor + long) {
            let size = (packed.cursor + long).max(4096).next_power_of_two();
            if let Some(buffer) = &packed.buffer {
                Held::Buffer.take(buffer.size());
            }
            packed.buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frost packed instances"),
                size,
                usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            Held::Buffer.add(size);
            packed.cursor = 0;
        }
        let buffer = packed.buffer.as_ref().expect("made above");
        self.queue.write_buffer(buffer, packed.cursor, bytes);
        let encoder = self.encoder.get_or_insert_with(|| {
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default())
        });
        let dest = self.buffers[to as usize].as_ref().expect("instance destination");
        encoder.copy_buffer_to_buffer(buffer, packed.cursor, dest, 0, long);
        packed.cursor += long;
    }
}
