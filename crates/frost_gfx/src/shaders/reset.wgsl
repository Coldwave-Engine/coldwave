// The depth reset before a view model's draws (`run/views.rs`): one triangle over the
// whole target at the far depth (0, reversed), which every sample takes whatever it held,
// tested by nothing and writing no colour. The rig is then drawn with the whole range of
// depth, tested against itself alone: no surface of the world is before it, and how its
// parts stand before one another has the precision the world's surfaces have.

@vertex
fn reset_vertex(@builtin(vertex_index) corner: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(corner & 1u) * 4 - 1);
    let y = f32(i32(corner >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn reset_fragment() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}
