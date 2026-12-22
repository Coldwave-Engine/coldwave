// ---- Motion (`steady.rs`): what a `distance` pass of a graph with `taa` writes beside how
// far ahead each surface is. Only in its pipelines' modules (`stage::specialize`), whose
// `mesh_vertex` also places each corner where it was (`MOTION`).

// What such a pass writes: how far ahead the surface is (`ahead_bytes`), and its motion.
struct Moving {
    @location(0) ahead: vec4<f32>,
    @location(1) motion: vec4<f32>,
}

// How far the pixel's surface moved since the frame `taa` kept, as a part of the frame
// across and down (where it was is where it is less this), how far ahead of the eye it
// was then (with perspective), and 1. A pixel with no surface keeps the zeros it is cleared
// to, and `taa` follows it by the cameras alone; a point that was behind the eye was two
// frames away, outside that frame.
fn motion(corner: Corner) -> vec4<f32> {
    let now = view.clip * vec4<f32>(corner.world, 1.0);
    let then = view.before * vec4<f32>(corner.then, 1.0);
    if then.w <= 0.0 {
        return vec4<f32>(2.0, 2.0, 0.0, 1.0);
    }
    // Where it is now as a frame not moved aside shows it, less where it was then.
    let moved = now.xy / now.w - view.moved.xy - then.xy / then.w;
    return vec4<f32>(moved * vec2<f32>(0.5, -0.5), then.w, 1.0);
}

@fragment
fn moving_distance_fragment(corner: Corner) -> Moving {
    return Moving(distance_of(corner), motion(corner));
}

// The same of a ground's tile, which has no mask.
@fragment
fn ground_moving_distance_fragment(corner: Corner) -> Moving {
    return Moving(ahead_bytes(corner.world), motion(corner));
}
