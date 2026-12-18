//! Indirect arguments seeded by the CPU and counted by compute when culling. First-instance stays zero: the vertex slice supplies
//! its base, so no INDIRECT_FIRST_INSTANCE extension is needed. WebGL2 draws directly.
use super::{Command, Held, Mesh};

#[derive(Debug, Default)]
pub(super) struct Arena {
    pub(super) supported: bool,
    buffer: Option<wgpu::Buffer>,
    cursor: u64,
    bytes: Vec<u8>,
}
impl Drop for Arena {
    fn drop(&mut self) {
        if let Some(buffer) = &self.buffer {
            Held::Buffer.take(buffer.size());
        }
    }
}
impl Arena {
    pub(super) fn new(supported: bool) -> Self {
        Self { supported, buffer: None, cursor: 0, bytes: Vec::new() }
    }
    pub(super) fn reset(&mut self) {
        self.cursor = 0;
    }
    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        commands: &[Command],
        meshes: &[Mesh],
        (culled, culled_buffer): (bool, Option<u32>),
    ) -> Option<(wgpu::Buffer, u64)> {
        if !self.supported {
            return None;
        }
        self.bytes.clear();
        // Whether the draws that follow read the culled instances: a view model's do not.
        let mut from_culled = culled;
        for command in commands {
            if let Command::MeshInstances(buffer, _) = *command {
                from_culled = culled && culled_buffer == Some(buffer);
            }
            if let Command::Mesh { mesh, first, count, tile, .. } = *command {
                let level = tile.map_or(0, |t| t.0) as usize;
                let indices = meshes
                    .get(mesh as usize)
                    .and_then(|mesh| mesh.levels.get(level))
                    .map_or(0, |level| level.count);
                let run = match (culled, from_culled) {
                    (true, true) => first,
                    (true, false) => u32::MAX,
                    (false, _) => 0,
                };
                for word in [indices, count, 0, 0, run] {
                    self.bytes.extend_from_slice(&word.to_le_bytes());
                }
            }
        }
        if self.bytes.is_empty() {
            return None;
        }
        let align = u64::from(device.limits().min_storage_buffer_offset_alignment).max(4);
        self.cursor = self.cursor.div_ceil(align) * align;
        let end = self.cursor + self.bytes.len() as u64;
        if self.buffer.as_ref().is_none_or(|buffer| buffer.size() < end) {
            // Old buffers remain alive in recorded commands until submission completes.
            let size = end.max(4096).next_power_of_two();
            if let Some(buffer) = &self.buffer {
                Held::Buffer.take(buffer.size());
            }
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frost indirect draws"),
                size,
                usage: wgpu::BufferUsages::INDIRECT
                    | wgpu::BufferUsages::COPY_DST
                    | if device.limits().max_storage_buffers_per_shader_stage >= 4 {
                        wgpu::BufferUsages::STORAGE
                    } else {
                        wgpu::BufferUsages::empty()
                    },
                mapped_at_creation: false,
            }));
            Held::Buffer.add(size);
        }
        let buffer = self.buffer.as_ref()?;
        queue.write_buffer(buffer, self.cursor, &self.bytes);
        let first = self.cursor;
        self.cursor = end;
        frost_profile::count("mesh_indirect_bytes", self.bytes.len() as u64);
        Some((buffer.clone(), first))
    }
}
