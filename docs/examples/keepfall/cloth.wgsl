// Cloth in the wind: a flag's corners swing about its pole (the Mesh's p0, p1 are the pole's
// x and z), more the further they are from it, in a wave that runs along it. The clock is
// the wind's (p[0].x, which a script writes).
fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let t = p[0].x;
    let off = world.xz - thing.xy;
    let d = length(off);
    if d < 0.02 {
        return world;
    }
    let side = vec2<f32>(-off.y, off.x) / d;
    let swing = sin(t * 5.0 - d * 2.2 + thing.x * 0.3) * 0.22 * d + sin(t * 8.3 - d * 4.0) * 0.06 * d;
    return vec3<f32>(world.x + side.x * swing, world.y + sin(t * 4.0 - d * 3.0) * 0.05 * d, world.z + side.y * swing);
}
