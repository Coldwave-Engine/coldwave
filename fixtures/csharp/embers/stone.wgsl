// Embers' surfaces, worked out from where a pixel is, so the engine's one-metre box scaled
// to a wall keeps stones of one size along it. The thing's own Mesh `p0` picks one:
//   0  dressed stone: courses half a metre high, blocks staggered, dark mortar
//   1  a crate's boards, on the box's own uv (a crate moves, so its wood goes with it)
//   2  iron plates a metre across with seams and rivets: the raised floor and ramps
// The Mesh's tint is the colour; this only shades it. No clock, no picture.

fn ember_hash(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1030));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}

fn ember_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = ember_hash(i);
    let b = ember_hash(i + vec2<f32>(1.0, 0.0));
    let c = ember_hash(i + vec2<f32>(0.0, 1.0));
    let d = ember_hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn ember_grain(p: vec2<f32>) -> f32 {
    return 0.5 * ember_noise(p) + 0.3 * ember_noise(p * 2.7 + 5.1) + 0.2 * ember_noise(p * 7.3 + 1.7);
}

// The two world axes a face lies along: x and z on a floor or top, else along the face.
fn ember_flat(world: vec3<f32>, normal: vec3<f32>) -> vec2<f32> {
    let n = abs(normal);
    if n.y > n.x && n.y > n.z {
        return world.xz;
    }
    if n.x > n.z {
        return vec2<f32>(world.z, world.y);
    }
    return vec2<f32>(world.x, world.y);
}

// Blocks `size` metres in a staggered bond: x, how far from a joint (metres); y, the block's
// own number from 0 to 1.
fn ember_blocks(q: vec2<f32>, size: vec2<f32>) -> vec2<f32> {
    let row = floor(q.y / size.y);
    let along = q.x / size.x + 0.5 * (row - 2.0 * floor(row * 0.5));
    let cell = vec2<f32>(floor(along), row);
    let f = vec2<f32>(fract(along) * size.x, (q.y / size.y - row) * size.y);
    let edge = min(min(f.x, size.x - f.x), min(f.y, size.y - f.y));
    return vec2<f32>(edge, ember_hash(cell * 1.37 + 11.0));
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let kind = thing.x;
    var shade = 1.0;
    if kind < 0.5 {
        let top = abs(normal.y) > 0.7;
        let q = ember_flat(world, normal);
        let block = ember_blocks(q, select(vec2<f32>(1.1, 0.5), vec2<f32>(0.75, 0.75), top));
        let mortar = smoothstep(0.008, 0.026, block.x);
        let lip = 1.0 + 0.10 * (1.0 - smoothstep(0.035, 0.09, block.x));
        shade = (0.8 + 0.32 * block.y) * (0.86 + 0.28 * ember_grain(q * 4.0)) * lip;
        shade = mix(0.5, shade, mortar);
        // Lower courses are darker and damper.
        shade *= mix(0.78, 1.0, smoothstep(0.0, 1.2, world.y));
    } else if kind < 1.5 {
        let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
        let frame = 1.0 - step(0.13, edge);
        let board = fract(uv.y * 4.0);
        let groove = smoothstep(0.0, 0.06, board) * smoothstep(1.0, 0.94, board);
        let brace = abs(uv.x - uv.y);
        let diagonal = 1.0 - step(0.09, brace);
        let wood = 0.82 + 0.25 * ember_noise(vec2<f32>(uv.x * 3.0, uv.y * 40.0) + floor(uv.y * 4.0) * 7.0);
        shade = select(mix(0.55, wood, groove), wood * 1.12, frame > 0.5 || diagonal > 0.5);
        shade *= mix(0.55, 1.0, smoothstep(0.0, 0.025, edge));
    } else {
        let q = ember_flat(world, normal);
        let plate = ember_blocks(q, vec2<f32>(1.0, 1.0));
        let seam = smoothstep(0.008, 0.022, plate.x);
        let cell = fract(q);
        let corner = min(length(cell - vec2<f32>(0.08, 0.08)), min(length(cell - vec2<f32>(0.92, 0.08)),
            min(length(cell - vec2<f32>(0.08, 0.92)), length(cell - vec2<f32>(0.92, 0.92)))));
        let rivet = 1.0 + 0.45 * (1.0 - smoothstep(0.018, 0.03, corner));
        let wear = ember_grain(q * 2.5 + 3.0);
        shade = (0.78 + 0.22 * plate.y) * (0.8 + 0.4 * wear) * rivet;
        shade = mix(0.3, shade, seam);
    }
    return vec4<f32>(color.rgb * shade, color.a);
}
