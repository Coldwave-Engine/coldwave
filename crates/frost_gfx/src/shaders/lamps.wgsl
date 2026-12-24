// Owns the tail of the view's block, where the lights past the strongest are; only in the
// modules that read them: the lit pipelines of a game that can have them (`many.wgsl`), and
// what the lamps of a game give its fog (`fog_light.rs`).

// The tail of the view's block (`grid.rs`): the view's own clip, the depth plane, the first
// slice's start and slices a unit, the lights in slot order, and a mask of lights for each
// tile of the picture (16 across, 8 down) and for each slice of depth (32).
struct Lamps {
    clip: mat4x4<f32>,
    plane: vec4<f32>,
    grid: vec4<f32>,
    lights: array<Light, 128>,
    tiles: array<vec4<u32>, 128>,
    slices: array<vec4<u32>, 32>,
}

// The lights whose reach meets the tile of the picture the point at `world` is in, a bit
// each. A point not ahead of the view's eye (a held thing's, nearer than its near end) is in
// every tile.
fn lamps_in_tile(world: vec3<f32>) -> vec4<u32> {
    let at = view.lamps.clip * vec4<f32>(world, 1.0);
    if !(at.w > 0.0) {
        return vec4<u32>(0xffffffffu);
    }
    let x = u32(clamp(floor((at.x / at.w * 0.5 + 0.5) * 16.0), 0.0, 15.0));
    let y = u32(clamp(floor((at.y / at.w * 0.5 + 0.5) * 8.0), 0.0, 7.0));
    return view.lamps.tiles[y * 16u + x];
}
