use crate::run::{BufferUse, Device};

#[test]
fn sparse_upload_shader_validates_without_a_device() {
    let module = naga::front::wgsl::parse_str(include_str!("../patch.wgsl")).unwrap();
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&module)
        .unwrap();
    assert_eq!(crate::batch::MESH_INSTANCE_BYTES, 32 * 4);
}

#[test]
fn sparse_updates_preserve_clean_slots_and_order_two_updates_before_submission() {
    let mut gfx = match super::super::Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ crate::GfxError::NoAdapter { .. }) => {
            return eprintln!(
            "SKIPPED sparse_updates_preserve_clean_slots_and_order_two_updates_before_submission: {error}"
        )
        }
        Err(error) => panic!("{error}"),
    };
    let gpu = &mut gfx.wgpu;
    let count = 257;
    let bytes = (count * crate::batch::MESH_INSTANCE_BYTES) as u64;
    let dest = gpu.buffer(bytes, BufferUse::MeshInstances);
    let mut draws: Vec<_> = (0..count)
        .map(|i| crate::MeshDraw {
            mesh: 0,
            rows: [[1.0, 0.0, 0.0, i as f32], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, -5.0]],
            color: crate::Color::rgb(i as u32),
            material: 0,
            own: [0.0; 4],
            look: crate::MeshDraw::MODEL_S,
            emission: [0.0; 4],
            tile: None,
            skin: 0,
            dither: 0.0,
            outline: crate::MeshDraw::NO_OUTLINE,
            uv: [0.0; 2],
            solid: false,
            impostors: false,
        })
        .collect();
    let mut packed = Vec::new();
    crate::batch::pack_meshes(&draws, &[], &mut packed);
    gpu.write(dest, &packed);
    // Repeat across submissions too: the per-pass input buffers are reused only
    // after their previous encoded users have been submitted.
    for frame in 0..3 {
        let mut witnesses = Vec::new();
        for phase in 0..2 {
            let dirty: Vec<_> = (0..count).map(|i| i % 2 == phase).collect();
            for (i, draw) in draws.iter_mut().enumerate() {
                if dirty[i] {
                    draw.rows[0][3] += (frame + phase + 1) as f32;
                    draw.dither = -(i as f32) / 300.0;
                    draw.own[0] = -0.0;
                }
            }
            assert!(gpu.patch_instances(dest, (&draws, &[]), &dirty));
            crate::batch::pack_meshes(&draws, &[], &mut packed);
            let read = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("test sparse readback"),
                size: bytes,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            gpu.encoder.as_mut().unwrap().copy_buffer_to_buffer(
                gpu.buffers[dest as usize].as_ref().unwrap(),
                0,
                &read,
                0,
                bytes,
            );
            witnesses.push((read, packed.clone()));
        }
        gpu.submit();
        for (read, expected) in witnesses {
            let (send, receive) = std::sync::mpsc::channel();
            read.map_async(wgpu::MapMode::Read, .., move |r| send.send(r).unwrap());
            gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            receive.recv().unwrap().unwrap();
            assert_eq!(&*read.get_mapped_range(..).unwrap(), expected);
        }
    }
}
