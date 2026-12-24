// Snow: each flake blows to the right and sinks, and comes round again: across the 60 metres
// of its box once, and down the 17 once, in the film's 24 seconds. The model holds each
// flake's corners round its place at the beginning, and its size in the colour's alpha.
fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    if abs(thing.x - 1.0) > 0.5 {
        return world;
    }
    let size = corner_color.a * 0.1;
    let from_middle = vec3<f32>(corner_uv * size, 0.0);
    var at = world - from_middle;
    let t = clock() / 24.0;
    let own = fract(at.z * 7.31) * 6.2832;
    at.x += 60.0 * t + 0.22 * sin(6.2832 * 9.0 * t + own);
    at.y -= 17.0 * t + 0.10 * sin(6.2832 * 7.0 * t + own * 2.0);
    at.x = fract((at.x + 30.0) / 60.0) * 60.0 - 30.0;
    at.y = fract(at.y / 17.0) * 17.0;
    return at + from_middle;
}
