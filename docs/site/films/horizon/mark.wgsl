// What lies on the ice and is light: cracks, the skate's track, blown snow, the moon's
// glints. Each is a ribbon flat on the ice (make.py), and its light is added to the mirror's
// under it. `uv.y`: across the ribbon, -1 to 1. `corner_color`: the light it adds.
//
// `thing.x`: 0, always there; 1, a glint: it shines while the moon stands over its place.
// `uv2`: a glint's own number (0 to 1), and how wide the moon's path is there, in pixels.
const ROUND: f32 = 0.26179938779914946;     // 2 pi / 24

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let across = uv.y * 2.4;
    var much = exp(-across * across);
    if thing.x > 0.5 {
        let a = clock() * ROUND;
        let x = 640.0 + 1000.0 * world.x / -world.z;
        let y = 360.0 + 1000.0 * (1.6 - world.y) / -world.z;
        let moon = vec2<f32>(639.97 - 5.13 * cos(a) + 51.18 * sin(a), 421.29 + 13.22 * cos(2.0 * a) + 12.86 * sin(2.0 * a));
        let off = (x - moon.x) / uv2.y;
        // On the moon's own mirror a glint is hardly brighter than the moon.
        let clear = 1.0 - 0.86 * smoothstep(49.0, 44.0, length(vec2<f32>(x, y) - moon));
        // It comes and goes on its own count of whole rounds, as the light slides over it.
        let own = uv2.x * 6.2832;
        let turns = floor(2.0 + uv2.x * 5.0 + thing.y);
        let ends = smoothstep(0.0, 0.32, uv.x) * smoothstep(1.0, 0.68, uv.x);
        much *= clear * exp(-off * off) * ends * (0.80 + 0.20 * sin(turns * a + own * 7.0) + thing.z * sin((turns + 9.0) * a + own * 3.0));
    }
    lit_rough = 1.0;
    lit_metal = 0.0;
    return vec4<f32>(linear(corner_color.rgb * max(much, 0.0)), 1.0);
}
