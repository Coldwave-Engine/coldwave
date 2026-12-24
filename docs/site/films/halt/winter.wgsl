// Everything solid in the picture: snow, and what snow lies on. A corner painted pure
// white is snow; whatever else it is wears its own pictures, a dust of snow on what faces
// up and a breath of rime. A corner's alpha is how much of the sky it sees (make.py).
//
// `picture_0`: noise that tiles (art/cloud.png). `thing`: p0 how much rime, p1 1 for what
// moves (its rime moves with it), p2 a colour factor (0: 1), p3 1 for what stays bare.
var<private> snowy: f32;
var<private> facet: vec3<f32>;
var<private> smooth_: vec3<f32>;
var<private> own_rough: f32;
var<private> own_metal: f32;
var<private> glints: f32;
var<private> open_: f32;

// The noise, one tile `wide` metres, read no finer than a pixel is there.
fn fleck(at: vec2<f32>, wide: f32, pixel_: f32) -> vec3<f32> {
    let level = log2(max(pixel_ * 256.0 / wide, 1.0));
    return textureSampleLevel(picture_0, picture_sampler, at / wide, level).rgb;
}

// The same on a wall, a roof or a drum: three sheets, each as far as the face looks its way.
fn laid(at: vec3<f32>, k: vec3<f32>, wide: f32, pixel_: f32) -> vec3<f32> {
    return fleck(at.zy, wide, pixel_) * k.x + fleck(at.xz, wide, pixel_) * k.y + fleck(at.xy, wide, pixel_) * k.z;
}

// How high the snow's skin stands at a place, in metres: slow waves, then grain.
fn skin(at: vec3<f32>, k: vec3<f32>, pixel_: f32) -> f32 {
    return laid(at + 3.1, k, 6.1, pixel_).r * 0.016 + laid(at, k, 1.7, pixel_).g * 0.0036
        + laid(at + 0.7, k, 0.47, pixel_).r * 0.0014 + laid(at + 0.31, k, 0.131, pixel_).g * 0.00066;
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let to_eye = view.eye.xyz - world;
    let far = length(to_eye);
    let pixel_ = far * 0.00058;
    let place_ = world - origin * thing.y;
    var k = pow(abs(face_normal), vec3<f32>(4.0));
    k /= k.x + k.y + k.z;
    open_ = color.a;
    snowy = step(0.90, min(color.r, min(color.g, color.b)));
    glints = 0.0;
    if snowy > 0.5 {
        smooth_ = normal;
        let e = max(pixel_, 0.0022);
        let t1 = normalize(cross(normal, vec3<f32>(0.31, 0.17, 0.93)));
        let t2 = cross(normal, t1);
        let h = skin(place_, k, pixel_);
        let bend = t1 * (skin(place_ + t1 * e, k, pixel_) - h) / e + t2 * (skin(place_ + t2 * e, k, pixel_) - h) / e;
        lit_normal = normalize(normal - bend * 0.85);
        let old = laid(place_ + 1.7, k, 7.7, pixel_).b;
        let grain = laid(place_, k, 0.071, pixel_).b;
        let white = 0.80 + 0.07 * old + 0.06 * (grain - 0.5);
        // A crystal here and there lies so that it flashes.
        let cell = floor(place_ * 260.0) / 16.0 + 0.03;
        let own = chance(cell);
        facet = normalize(normal + (own.xyz - 0.5) * 1.7);
        glints = step(0.86, own.w) * smoothstep(9.0, 3.5, far) * (0.35 + own.x);
        own_rough = 0.62;
        own_metal = 0.0;
        lit_rough = 0.85;
        lit_metal = 0.0;
        // Where little sky gets in, what there is has been from snow to snow and is bluer.
        let deep = mix(vec3<f32>(0.40, 0.47, 0.58), vec3<f32>(1.0), open_);
        return vec4<f32>(white * vec3<f32>(0.965, 0.985, 1.0) * deep, 1.0);
    }
    let broad = laid(place_, k, 1.9, pixel_).r;
    let small = laid(place_ + 2.3, k, 0.33, pixel_).g;
    let tiny = laid(place_ + 0.9, k, 0.09, pixel_).r;
    var base = color.rgb * select(thing.z, 1.0, thing.z == 0.0);
    // Dust of snow where it can lie.
    let up = face_normal.y;
    let lies = smoothstep(0.62, 0.90, up + (small - 0.5) * 0.55 + (broad - 0.5) * 0.35) * (1.0 - step(0.5, thing.w));
    // Rime: in patches, on edges the wind meets, thinnest on what is smooth.
    let much = thing.x * smoothstep(0.42, 0.95, broad * 0.45 + small * 0.30 + tiny * 0.30 + up * 0.25);
    base = mix(base, vec3<f32>(0.40, 0.46, 0.54), clamp(much, 0.0, 0.85));
    base = mix(base, vec3<f32>(0.74, 0.77, 0.80), lies * 0.92);
    lit_rough = mix(lit_rough, 0.85, clamp(max(much, lies), 0.0, 1.0));
    lit_metal = lit_metal * (1.0 - max(much, lies));
    lit_normal = normalize(mix(lit_normal, face_normal, lies * 0.7));
    own_rough = lit_rough;
    own_metal = lit_metal;
    return vec4<f32>(base * mix(0.35, 1.0, open_), 1.0);
}
