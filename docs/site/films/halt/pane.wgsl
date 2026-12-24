// A window: frost grown in from its edges, lit through from the room behind it. The house's
// panes are clear in the middle and the room is seen through them; a coach's (`thing.x`
// 1) are steamed over and glow.
//
// `thing`: p0 which; p1 how bright; p2 a window's own number.
var<private> through: vec3<f32>;

fn ferns(at: vec2<f32>) -> f32 {
    let a = textureSampleLevel(picture_0, picture_sampler, at * 0.55, 0.0).rgb;
    let b = textureSampleLevel(picture_0, picture_sampler, at * vec2<f32>(1.9, 1.3) + a.xy * 0.35, 0.0).rgb;
    let c = textureSampleLevel(picture_0, picture_sampler, at * 4.7 + b.xy * 0.22, 0.0).rgb;
    return a.r * 0.40 + b.g * 0.36 + c.b * 0.24;
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    lit_rough = 0.10;
    lit_metal = 0.0;
    let warm = vec3<f32>(1.0, 0.50, 0.17);
    if thing.x > 0.5 {
        let place_ = vec2<f32>(world.z - origin.z, world.y - origin.y);
        let number = floor(place_.x / 1.42);
        let own = chance(vec3<f32>(number, 1.0, 2.0) / 16.0 + 0.02);
        let lamp = exp(-pow(length((uv - vec2<f32>(0.5, 0.92)) * vec2<f32>(1.1, 1.0)), 2.0) * 3.2);
        let fog_ = ferns(place_ * 0.9);
        let blind = smoothstep(0.80 + 0.1 * own.y, 0.83 + 0.1 * own.y, uv.y) * step(0.35, own.x);
        let head = smoothstep(0.20, 0.13, length((uv - vec2<f32>(0.30 + 0.4 * own.z, 0.22)) * vec2<f32>(1.5, 0.75))) * step(0.45, own.w);
        through = warm * thing.y * (0.35 + 1.1 * lamp) * (0.70 + 0.5 * fog_) * (1.0 - 0.55 * blind) * (1.0 - 0.72 * head);
        return vec4<f32>(vec3<f32>(0.01), 0.985);
    }
    let from_edge = min(min(uv.x, 1.0 - uv.x) * 0.9, min(uv.y * 0.75, (1.0 - uv.y) * 1.5));
    let half_ = abs(uv.x - 0.5) * 0.9;
    let rime = ferns(world.xy * vec2<f32>(1.0, 1.0) + world.z);
    let d = min(from_edge, half_ + 0.05);
    let frost = smoothstep(0.30, 0.0, d - 0.17 * (rime - 0.35)) * (0.55 + 0.75 * rime);
    through = warm * thing.y * (0.10 + 1.15 * frost) * (0.72 + 0.45 * uv.y);
    return vec4<f32>(vec3<f32>(0.10, 0.12, 0.14) * frost, clamp(0.06 + 0.84 * frost, 0.0, 0.95));
}
