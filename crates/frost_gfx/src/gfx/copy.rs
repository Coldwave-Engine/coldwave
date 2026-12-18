//! GPU copies that compact stable instance slots in pass order.
use super::Wgpu;
impl Wgpu {
    pub(super) fn copy_instances(&mut self, from: u32, to: u32, read: u64, write: u64, bytes: u64) {
        let encoder = self.encoder.get_or_insert_with(|| {
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default())
        });
        encoder.copy_buffer_to_buffer(
            self.buffers[from as usize].as_ref().expect("instance source"),
            read,
            self.buffers[to as usize].as_ref().expect("instance destination"),
            write,
            bytes,
        );
    }
}
