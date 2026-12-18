//! Runs on a real adapter: the two kernels must preserve every survivor's packed
//! bytes, write exact indirect counts, and isolate two views before one submission.
use crate::run::{BufferUse, Device};

const BYTES: usize = crate::batch::MESH_INSTANCE_BYTES;

#[test]
fn gpu_survivors_and_indirect_counts_match_cpu_across_views_and_workgroups() {
    let mut gfx = match super::super::Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ crate::GfxError::NoAdapter { .. }) => {
            return eprintln!(
                "SKIPPED gpu_survivors_and_indirect_counts_match_cpu_across_views_and_workgroups: {error}"
            )
        }
        Err(error) => panic!("{error}"),
    };
    let gpu = &mut gfx.wgpu;
    let runs = [(0, 65), (65, 129), (194, 3), (197, 257)];
    let count = 454usize;
    let bytes = (count * crate::batch::MESH_INSTANCE_BYTES) as u64;
    let source = gpu.buffer(bytes, BufferUse::MeshInstances);
    let dest = gpu.buffer(bytes, BufferUse::MeshInstances);
    assert!(gpu.compute_culling(), "adapter must support compute culling");
    let source_words: Vec<u8> =
        (0..count * crate::batch::MESH_INSTANCE_BYTES / 4).flat_map(|i| (i as u32).to_le_bytes()).collect();
    gpu.write(source, &source_words);
    let slots: Vec<usize> = (0..count).rev().collect();
    let bounds: Vec<_> = (0..count)
        .map(|i| {
            if i % 31 == 0 {
                [0., 0., 0., -1.]
            } else if (194..197).contains(&i) {
                [100., 0., 0.5, 0.1]
            } else {
                [(i % 7) as f32 - 3., 0., 0.5, 0.1]
            }
        })
        .collect();
    let mut witnesses = Vec::new();
    for shift in [0., -2.] {
        let clip = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., shift, 0., 0., 1.];
        let planes = crate::cull::planes(&clip);
        let mut plan = crate::cull::Plan::default();
        plan.keep(&planes, &runs, &slots, &bounds);
        assert!(gpu.cull(source, dest, &plan));
        let args = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("test indirect"),
            size: runs.len() as u64 * 20,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::INDIRECT
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let words: Vec<u8> = runs
            .iter()
            .flat_map(|&(first, count)| [3, count as u32, 0, 0, first as u32])
            .flat_map(u32::to_le_bytes)
            .collect();
        gpu.queue.write_buffer(&args, 0, &words);
        let encoder = gpu.encoder.as_mut().unwrap();
        gpu.culler.as_ref().unwrap().arguments(&gpu.device, encoder, &args, 0, args.size(), None);
        let read = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("test cull readback"),
            size: bytes + args.size(),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_buffer_to_buffer(gpu.buffers[dest as usize].as_ref().unwrap(), 0, &read, 0, bytes);
        encoder.copy_buffer_to_buffer(&args, 0, &read, bytes, args.size());
        witnesses.push((read, planes));
    }
    gpu.submit();
    for (read, planes) in witnesses {
        let (send, receive) = std::sync::mpsc::channel();
        read.map_async(wgpu::MapMode::Read, .., move |r| send.send(r).unwrap());
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        receive.recv().unwrap().unwrap();
        let mapped = read.get_mapped_range(..).unwrap();
        for (run, &(first, count)) in runs.iter().enumerate() {
            let visible: Vec<_> =
                (first..first + count).filter(|&i| crate::cull::visible(bounds[i], &planes)).collect();
            for (to, &from) in visible.iter().enumerate() {
                assert_eq!(
                    &mapped[(first + to) * BYTES..(first + to + 1) * BYTES],
                    &source_words[slots[from] * BYTES..(slots[from] + 1) * BYTES]
                );
            }
            let at = bytes as usize + run * 20;
            let got: Vec<u32> =
                mapped[at..at + 20].as_chunks::<4>().0.iter().map(|w| u32::from_le_bytes(*w)).collect();
            assert_eq!(got, [3, visible.len() as u32, 0, 0, 0]);
        }
    }
}
