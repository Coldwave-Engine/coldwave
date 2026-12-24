// The light in the air: the way the sun goes through the broken roof and the windows, seen
// because there is dust and damp in it. A square before the eye that covers the picture; for
// each pixel the way from the eye to the first whole surface (`behind`) is walked in short
// steps, each asked whether the sun reaches it, by the same map that casts the hall's
// shadows, and how thick the air is there; and what they send this way is added.
//
// `Material`: p0..p2 the way the eye looks, p3 how far the walk goes; p4 how thick, p5 how
// much it drifts (metres a second), p6 how much more towards the sun, p7 where the hall ends
// (z): past it is the open air, whose mist sea.wgsl draws.
// This reads the engine's own sun map (`shadow_map`, `view.shadow`), which no page of the
// reference promises; when the engine's fog takes the sun's light itself, this file goes.
// How much dust is at a place: slow rolls bent by one another, no hash and no picture.
fn dust(p: vec3<f32>) -> f32 {
    let q = p + 0.9 * sin(p.yzx * 0.83 + vec3<f32>(0.0, 1.7, 4.1));
    let r = q * 2.3 + 0.7 * sin(q.zxy * 1.9 + vec3<f32>(2.2, 0.4, 5.3));
    return 0.5 + 0.28 * sin(q.x * 0.9 + 1.3 * q.z) * sin(q.y * 1.1 - 0.7 * q.z) + 0.22 * sin(r.x + r.y) * sin(r.z - 0.8 * r.y);
}

fn sun_at(at: vec3<f32>) -> f32 {
    let q = view.shadow * vec4<f32>(at, 1.0);
    let s = vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5);
    let open_ = textureSampleCompareLevel(shadow_map, shadow_sampler, s, q.z + view.shadowed.w);
    let out = any(s < vec2<f32>(0.0)) || any(s > vec2<f32>(1.0)) || q.z < 0.0 || q.z > 1.0;
    return select(open_, 1.0, out);
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let eye = view.eye.xyz;
    let to_here = world - eye;
    let along = length(to_here);
    let ray = to_here / along;
    let ahead_here = max(dot(to_here, p[0].xyz), 0.001);
    var end = min(along * (1.0 + min(behind(world), 1000.0) / ahead_here), p[0].w);
    // The hall ends at its last wall: no walking on over the sea.
    if ray.z < 0.0 {
        end = min(end, (p[1].w - eye.z) / ray.z);
    }
    let count = 48;
    let size = max(end, 0.0) / f32(count);
    let n = fract(52.9829189 * fract(dot(floor(pixel), vec2<f32>(0.06711056, 0.00583715))) + 0.61803399 * floor(clock() * 480.0 + 0.5));
    let run = clock() * p[1].y;
    var sum = 0.0;
    for (var i = 0; i < count; i++) {
        let far = (f32(i) + n) * size;
        let at = eye + ray * far;
        let sunny = sun_at(at);
        let drift = at + vec3<f32>(run, -0.35 * run, 0.6 * run);
        let thick = 0.12 + 1.35 * dust(drift) * dust(drift) * (0.4 + 0.9 * dust(drift * 3.1 + 7.0));
        // Thicker low over the water, and gone softly at the hall's end.
        let low = 0.75 + 0.7 * exp(-max(at.y, 0.0) / 2.2);
        sum += sunny * thick * low * exp(-far * 0.045);
    }
    let towards = dot(ray, -view.sun.xyz);
    let g = p[1].z;
    let phase = (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * towards, 1.5);
    lit_rough = 1.0;
    lit_metal = 1.0;
    return vec4<f32>(0.0, 0.0, 0.0, clamp(sum * size * p[1].x * phase, 0.0, 1.0));
}
