//! What the mesh pipelines read from their vertex buffers: a mesh's corners, its
//! instances, an outline's smoothed normals and a ground tile's corners, as `batch.rs`
//! and `tiles.rs` pack them.

use crate::batch::{CORNER_BYTES, MESH_INSTANCE_BYTES};

/// Placed meshes' instances, as `batch.rs` packs them: three rows, a colour, the thing's own
/// four numbers, its look, emission, a tile's place, its skin and what its uv is moved by.
const INSTANCES: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: MESH_INSTANCE_BYTES as u64,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![
        3 => Float32x4,
        4 => Float32x4,
        5 => Float32x4,
        6 => Uint8x4,
        8 => Float32x4,
        10 => Float32x4,
        11 => Float32x4,
        12 => Float32x4,
        13 => Uint32,
        15 => Float32x2,
    ],
};

/// A mesh's corners, as `batch.rs` packs them.
const CORNERS: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: CORNER_BYTES,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Uint8x4,
        7 => Float32x4,
        9 => Float32x4,
    ],
};

/// A mesh's corners and its instances.
pub(super) const MESH_BUFFERS: [Option<wgpu::VertexBufferLayout<'static>>; 2] =
    [Some(CORNERS), Some(INSTANCES)];

/// Bytes one corner's smoothed normal takes on the device, for an outline: three floats.
const HULL_BYTES: u64 = 12;

/// What an outline's hull reads beside a mesh's corners and its instances: each corner's
/// smoothed normal.
pub(super) const OUTLINE_BUFFERS: [Option<wgpu::VertexBufferLayout<'static>>; 3] = [
    Some(CORNERS),
    Some(INSTANCES),
    Some(wgpu::VertexBufferLayout {
        array_stride: HULL_BYTES,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![14 => Float32x3],
    }),
];

/// A ground tile's corners (a height, and a normal in two 16-bit numbers: `tiles.rs`) and
/// the instances.
pub(super) const GROUND_BUFFERS: [Option<wgpu::VertexBufferLayout<'static>>; 2] = [
    Some(wgpu::VertexBufferLayout {
        array_stride: crate::tiles::GROUND_CORNER_BYTES,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32, 1 => Snorm16x2],
    }),
    Some(INSTANCES),
];

/// A see-through thing's alpha in a pass `taa` steadies (`Mode::marks`): what is behind kept
/// as much as it lets through, so the target's alpha is what nothing see-through covers, the
/// mask `taa` reads (a whole thing, drawn by a plain pipeline, still writes 1).
pub(super) const MARKED: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::Zero,
    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
    operation: wgpu::BlendOperation::Add,
};
