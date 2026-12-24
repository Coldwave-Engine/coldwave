// Falling snow: thousands of small squares that face the eye. A flake's corner says where
// in the unit box it is; the box is laid round the eye over and over, so that there is
// always snow and none is ever made. `clock()` moves it, so the shutter streaks it.
//
// `thing`: the box's width, height and depth in metres; the flake's size (metres).
// `Material`: p0..p2 the eye, p3 how far ahead of the eye the box begins (metres);
// p4..p6 the way it looks; p7 the train's front, z; p8 how strong its great lamp is.
const TRACK: f32 = 2.75;
const RAIL: f32 = -0.75;

fn drifted(at: vec3<f32>, own: vec3<f32>, t: f32) -> vec3<f32> {
    let gust = 0.55 + 0.30 * sin(t * 0.37 + 1.0) + 0.18 * sin(t * 0.83);
    let fall = 0.80 + 0.55 * own.x;
    let lean = vec3<f32>(-0.62 * t - 0.30 * cos(t * 0.37 + 1.0) / 0.37 * 0.55, -fall * t, 0.24 * t);
    let a = t * (1.1 + 1.6 * own.y) + own.z * 6.283;
    let b = t * (0.7 + 1.3 * own.z) + own.x * 6.283;
    return at + lean + vec3<f32>(sin(a) * 0.085, 0.035 * sin(a + b), cos(b) * 0.085) * (0.6 + gust);
}

// How wide a flake is drawn `far` metres off: never under a pixel; and out of focus near
// the lens, whose sharp plane is nine metres away.
fn width_of(own: f32, far: f32) -> f32 {
    let true_ = thing.w * (0.55 + 0.9 * own);
    let blur = 0.021 * abs(1.0 - far / 9.0) * step(far, 9.0);
    return max(sqrt(true_ * true_ + blur * blur), far * 0.00074);
}

fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    // The four corners stand a hair apart in the model: here they are one place again, or
    // the box's edge would part them.
    let seed = floor((world - origin) * 4096.0 + 0.5) / 4096.0;
    let own = fract(seed * vec3<f32>(91.7, 57.3, 73.9) + seed.yzx * 13.1);
    let eye = p[0].xyz;
    let box = thing.xyz;
    let middle = eye + vec3<f32>(0.0, 0.0, -box.z * 0.5 - p[0].w) + vec3<f32>(p[1].x * box.z * 0.5, 0.0, 0.0);
    var at = drifted(seed * box, own, clock());
    at = middle + (fract((at - middle) / box + 0.5) - 0.5) * box;
    let far = distance(at, eye);
    // Only the few of the nearest box come close to the lens.
    let from_ = select(2.6, 0.45, thing.x < 5.0);
    var wide = width_of(own.y, far) * smoothstep(from_, from_ * 1.7, far);
    // None falls through the roof, or through the train.
    let under_eave = step(-8.6, at.x) * step(at.x, -1.66) * step(-13.9, at.z) * step(at.z, -5.85) * step(at.y, 6.7 - abs(at.x + 5.1) * 0.86 - 1.05);
    let in_train = step(abs(at.x - TRACK), 1.45) * step(at.z, p[1].w + 0.3) * step(at.y, 3.35);
    wide *= (1.0 - under_eave) * (1.0 - in_train);
    // It fades in and out at the box's sides.
    let ahead = p[1].xyz;
    let right = normalize(cross(ahead, vec3<f32>(0.0, 1.0, 0.0)));
    let over = cross(right, ahead);
    let corner_ = corner_uv * 2.0 - 1.0;
    return at + (right * corner_.x + over * corner_.y) * wide * 0.5;
}
