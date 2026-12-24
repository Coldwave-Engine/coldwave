// A soft round light: a star, a flake of snow, the halo of a lamp. `uv`: -1 to 1 across it.
// `corner_color`: the light it adds. `thing.x`: 0 a star, 1 a flake (drift.wgsl moves it),
// 2 a halo.
const ROUND: f32 = 0.26179938779914946;     // 2 pi / 24

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let r2 = dot(uv, uv);
    var much = max(exp(-r2 * 4.5) - 0.0111, 0.0);
    if thing.x < 1.5 {
        // A star is gone behind the moon, and a flake before it is no brighter than it is.
        let a = clock() * ROUND;
        let x = 640.0 + 1000.0 * world.x / -world.z;
        let y = 360.0 - abs((world.y - 1.6) * 1000.0 / -world.z);
        let moon = vec2<f32>(639.97 - 5.13 * cos(a) + 51.18 * sin(a), 298.71 - 13.22 * cos(2.0 * a) - 12.86 * sin(2.0 * a));
        much *= smoothstep(46.5, 56.0, distance(vec2<f32>(x, y), moon));
    }
    if thing.x < 0.5 {
        // And unsteady in its own time.
        let a = clock() * ROUND;
        let own = uv2.x;
        much *= 0.86 + 0.14 * sin(a * floor(5.0 + 13.0 * own) + own * 91.0) * smoothstep(0.55, 1.0, own);
    } else if thing.x > 1.5 {
        much = pow(max(1.0 - sqrt(r2), 0.0), 2.2);
    }
    lit_rough = 1.0;
    lit_metal = 0.0;
    return vec4<f32>(linear(corner_color.rgb * much), 1.0);
}
