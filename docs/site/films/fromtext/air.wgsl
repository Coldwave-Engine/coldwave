// The light a lamp gives the mist round it: worked out along each pixel's line of sight,
// from the eye to the first whole surface behind (`behind`), for a lamp whose light thins
// with the square of the way: the integral of 1 / (h^2 + t^2) in closed form. Drawn on a
// plane that faces the eye, `thing.x` metres nearer than the lamp, and added.
//
// `Material`: p0..p2 the eye's place, p4..p6 the way it looks (director.luau writes them).
// `thing`: how much nearer than the lamp the plane stands, how thick the mist is, how far
// from the lamp its light is gone, how large the lamp is (metres).
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let eye = p[0].xyz;
    let to_lamp = origin - eye;
    let far = length(to_lamp) + thing.x;
    let lamp = normalize(to_lamp) * far;
    let to_here = world - eye;
    let along = length(to_here);
    let ray = to_here / along;
    let ahead_here = max(dot(to_here, p[1].xyz), 0.001);
    let end = along * (1.0 + min(behind(world), 1000.0) / ahead_here);
    let nearest = dot(lamp, ray);
    let off = max(dot(lamp, lamp) - nearest * nearest, 0.0);
    let h = sqrt(off + thing.w * thing.w);
    let light = (atan((end - nearest) / h) + atan(nearest / h)) / h;
    let edge = clamp(1.0 - off / (thing.z * thing.z), 0.0, 1.0);
    lit_rough = 1.0;
    lit_metal = 1.0;
    return vec4<f32>(0.0, 0.0, 0.0, thing.y * light * edge * edge);
}
