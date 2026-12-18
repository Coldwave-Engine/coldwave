// Flint's surfaces, worked out from where a pixel is in the world, so the engine's
// one-metre box scaled to a wall or a floor keeps stones of one size along it. The
// thing's own Mesh `p0` picks one:
//   0  flagstones a metre and a half square: the yard's floor and the walkway's top
//   1  ashlar, blocks 1.2 by 0.6 metres in a staggered bond: the walls
//   2  rendered blocks, plain but for a faint grain: the cover and the ramp
// The Mesh's tint is the colour; this only shades it, by a tenth at most, so the light and
// the shadows carry the picture. Joints are soft bands a few centimetres wide and faint:
// a hard thin line shimmers far off, where it is thinner than a pixel. No clock, no picture.

fn flint_hash(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1030));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}

fn flint_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = flint_hash(i);
    let b = flint_hash(i + vec2<f32>(1.0, 0.0));
    let c = flint_hash(i + vec2<f32>(0.0, 1.0));
    let d = flint_hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// The two world axes a face lies along: x and z on a floor or a top, else along the face.
fn flint_flat(world: vec3<f32>, normal: vec3<f32>) -> vec2<f32> {
    let n = abs(normal);
    if n.y > n.x && n.y > n.z {
        return world.xz;
    }
    if n.x > n.z {
        return vec2<f32>(world.z, world.y);
    }
    return vec2<f32>(world.x, world.y);
}

// Blocks `size` metres, each row moved along by `stagger` of a block: x, how far the point
// is from the nearest joint in metres; y, the block's own number from 0 to 1.
fn flint_blocks(q: vec2<f32>, size: vec2<f32>, stagger: f32) -> vec2<f32> {
    let row = floor(q.y / size.y);
    let along = q.x / size.x + stagger * (row - 2.0 * floor(row * 0.5));
    let cell = vec2<f32>(floor(along), row);
    let f = vec2<f32>(fract(along) * size.x, (q.y / size.y - row) * size.y);
    let edge = min(min(f.x, size.x - f.x), min(f.y, size.y - f.y));
    return vec2<f32>(edge, flint_hash(cell * 1.37 + 11.0));
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let kind = thing.x;
    let q = flint_flat(world, normal);
    let grain = 0.94 + 0.06 * flint_noise(q * 3.0) + 0.03 * flint_noise(q * 11.0 + 4.0);
    var shade = grain;
    if kind < 0.5 {
        if abs(normal.y) > 0.7 {
            let stone = flint_blocks(q, vec2<f32>(1.5, 1.5), 0.0);
            let joint = smoothstep(0.0, 0.05, stone.x);
            shade = grain * (0.95 + 0.08 * stone.y) * mix(0.86, 1.0, joint);
        }
    } else if kind < 1.5 {
        let block = flint_blocks(q, vec2<f32>(1.2, 0.6), 0.5);
        let joint = smoothstep(0.0, 0.035, block.x);
        shade = grain * (0.95 + 0.08 * block.y) * mix(0.84, 1.0, joint);
    }
    return vec4<f32>(color.rgb * shade, color.a);
}
