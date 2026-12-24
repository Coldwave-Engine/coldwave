// The night, on one upright sheet four kilometres off: the sky's own colour, the moon's halo,
// three curtains of the aurora and the moon. Under the horizon the same again upside down,
// which is what clear ice shows. Colours are worked out as they are seen (sRGB, 0 to 255),
// lengths in pixels of a picture 1280 by 720, and the 24 seconds of `clock()` are one round.
//
// `picture_0` is the aurora's score (NOTES.md): across it the picture's 1280 pixels, down it
// the 24 seconds, in four parts: how bright each curtain's near light and its tall rays are,
// then where the lower edge of each hangs, in two halves of 16 bits.
const ROUND: f32 = 0.26179938779914946;     // 2 pi / 24

fn part(x: i32, y: i32, which: i32) -> vec3<f32> {
    return textureLoad(picture_0, vec2<i32>(clamp(x, 0, 319), ((y % 90) + 90) % 90 + which * 90), 0).rgb;
}

fn spline(f: f32) -> vec4<f32> {
    let g = 1.0 - f;
    return vec4<f32>(g * g * g, 3.0 * f * f * f - 6.0 * f * f + 4.0, 3.0 * g * g * g - 6.0 * g * g + 4.0, f * f * f) / 6.0;
}

fn hum(x: f32, k: f32) -> f32 {
    let i = floor(x);
    let f = x - i;
    let a = chance(vec3<f32>(i, k, 3.0) / 16.0 + 0.01).x;
    let b = chance(vec3<f32>(i + 1.0, k, 3.0) / 16.0 + 0.01).x;
    return mix(a, b, f * f * (3.0 - 2.0 * f)) * 2.0 - 1.0;
}

// One curtain's light `up` pixels over its edge: `near` close to it, `tall` in its high rays.
fn curtain(up: f32, reach: f32, near: f32, tall: f32, n: mat4x3<f32>, t: mat4x3<f32>) -> vec3<f32> {
    let rise = clamp((up + 3.5) / 7.5, 0.0, 1.0);
    let d = max(up, 0.0) / reach;
    let fall = exp(-d / vec4<f32>(9.0, 24.0, 60.0, 150.0));
    return rise * rise * (3.0 - 2.0 * rise) * (n * fall * near + t * fall * tall);
}

fn moon_at(a: f32) -> vec2<f32> {
    return vec2<f32>(639.97 - 5.13 * cos(a) + 51.18 * sin(a), 298.71 - 13.22 * cos(2.0 * a) - 12.86 * sin(2.0 * a));
}

fn cell(p: vec2<f32>, k: f32) -> f32 {
    return chance(vec3<f32>(p.x, k, p.y) / 16.0 + 0.01).x;
}

fn cloud(p: vec2<f32>, k: f32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(cell(i, k), cell(i + vec2<f32>(1.0, 0.0), k), u.x), mix(cell(i + vec2<f32>(0.0, 1.0), k), cell(i + vec2<f32>(1.0, 1.0), k), u.x), u.y);
}

// The moon's face, `p` from its middle in parts of its radius: pale, a little darker to its
// rim, with the grey of its seas.
fn face(p: vec2<f32>) -> vec3<f32> {
    let r = length(p);
    let bent = p + 0.16 * vec2<f32>(cloud(p * 3.1 + 7.0, 31.0) - 0.5, cloud(p * 3.1 + 19.0, 33.0) - 0.5);
    var sea = 0.0;
    sea += smoothstep(0.34, 0.05, length((bent - vec2<f32>(-0.66, 0.10)) * vec2<f32>(1.0, 0.62)));
    sea += 0.8 * smoothstep(0.30, 0.04, length(bent - vec2<f32>(-0.42, 0.52)));
    sea += smoothstep(0.36, 0.05, length((bent - vec2<f32>(0.46, 0.50)) * vec2<f32>(0.8, 1.1)));
    sea += 0.7 * smoothstep(0.34, 0.05, length((bent - vec2<f32>(0.02, -0.72)) * vec2<f32>(0.6, 1.1)));
    sea += 0.45 * smoothstep(0.30, 0.05, length(bent - vec2<f32>(0.34, -0.22)));
    let rough = cloud(p * 5.0, 35.0) * 0.55 + cloud(p * 11.0, 37.0) * 0.30 + cloud(p * 23.0, 39.0) * 0.15;
    let shade = min(sea, 1.15) * (0.55 + 0.9 * rough) * vec3<f32>(17.0, 14.0, 10.0) + (rough - 0.5) * vec3<f32>(10.0, 9.0, 7.0);
    let rim = r * r;
    return vec3<f32>(228.0, 234.0, 243.0) - shade - rim * rim * vec3<f32>(17.0, 11.0, 5.0);
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let x = uv.x;
    let ice = uv.y > 360.0;
    let y = select(uv.y, 720.0 - uv.y, ice);
    let t = clock();
    let a = t * ROUND;

    // The sky: a colour for each height, darker to the sides.
    let v = (360.0 - y) / 360.0;
    let s = (x - 640.0) * (x - 640.0) / 409600.0;
    let q = s * s;
    var c = vec3<f32>(52.69, 86.875, 116.843) + s * vec3<f32>(9.196, 8.749, 23.947) + q * vec3<f32>(-30.196, -40.751, -71.06);
    c += v * (vec3<f32>(-108.383, -118.027, -113.209) + s * vec3<f32>(-39.806, -124.888, -200.52) + q * vec3<f32>(94.351, 158.487, 273.444));
    c += v * v * (vec3<f32>(171.975, 236.029, 165.268) + s * vec3<f32>(85.635, 249.819, 336.253) + q * vec3<f32>(-117.795, -225.921, -361.466));
    c += v * v * v * (vec3<f32>(-299.011, -422.455, -339.468) + s * vec3<f32>(-47.418, -128.361, -153.215) + q * vec3<f32>(49.619, 107.585, 156.559));
    c += v * v * v * v * (vec3<f32>(286.19, 289.35, 249.454) + v * vec3<f32>(-102.177, -57.943, -51.689));
    c += 15.0 * exp(-(360.0 - y) / 21.0) * vec3<f32>(1.0, 1.03, 1.07);
    if ice {
        c += vec3<f32>(-1.073, 2.381, 1.455) + v * (vec3<f32>(10.9, -8.629, 0.736) + v * (vec3<f32>(-23.197, 13.835, -3.51) + v * vec3<f32>(13.768, -7.03, 2.447)));
    }

    // The moon's halo.
    let moon = moon_at(a);
    let off = vec2<f32>(x, y) - moon;
    let r = length(off);
    let r2 = r * r;
    c += exp(-r2 / 4050.0) * vec3<f32>(55.516, 60.408, 60.501) + exp(-r2 / 12800.0) * vec3<f32>(36.453, 33.134, 31.659) + exp(-r2 / 45000.0) * vec3<f32>(-12.574, -13.426, -26.355);
    c += exp(-r / 60.0) * vec3<f32>(-146.054, -152.989, -185.488) + exp(-r / 140.0) * vec3<f32>(99.987, 105.849, 151.971);

    // The aurora: the score read smoothly at this column and this moment.
    let col = (x - 2.0) / 4.0;
    let row = t * 3.75;
    let ci = floor(col);
    let ri = floor(row);
    let cw = spline(col - ci);
    let rw = spline(row - ri);
    var w0 = vec3<f32>(0.0);
    var w1 = vec3<f32>(0.0);
    var e0 = vec3<f32>(0.0);
    var e1 = vec3<f32>(0.0);
    for (var j = 0; j < 4; j++) {
        for (var i = 0; i < 4; i++) {
            let w = cw[i] * rw[j];
            let at = vec2<i32>(i32(ci) + i - 1, i32(ri) + j - 1);
            let l0 = part(at.x, at.y, 0);
            let l1 = part(at.x, at.y, 1);
            w0 += w * l0 * l0;
            w1 += w * l1 * l1;
            e0 += w * part(at.x, at.y, 2);
            e1 += w * part(at.x, at.y, 3);
        }
    }
    w0 *= 130.0;
    w1 *= 130.0;
    let edges = 90.0 + vec3<f32>(e0.x * 256.0 + e0.y, e0.z * 256.0 + e1.x, e1.y * 256.0 + e1.z) * 255.0 / 256.0;
    // Rays finer than the score holds, each drifting a little: whole rounds in the 24 seconds.
    let sway = x + 5.0 * sin(a + x * 0.011) + 3.0 * sin(2.0 * a + x * 0.023);
    let fine = 1.0 + 0.075 * hum(sway * 0.13, 51.0) + 0.035 * hum(sway * 0.31, 53.0);
    var lights = curtain(edges.x - y, 1.0, w0.x, w0.y,
        mat4x3<f32>(vec3<f32>(0.2151, -0.6309, -0.2552), vec3<f32>(0.0539, 2.1293, 1.0117), vec3<f32>(0.6093, -0.3634, 0.6802), vec3<f32>(-0.344, -0.1349, -0.5216)),
        mat4x3<f32>(vec3<f32>(0.2542, 0.6128, 0.6478), vec3<f32>(-0.1951, -1.7045, -1.24), vec3<f32>(0.0732, 2.1503, 0.8837), vec3<f32>(0.5173, -0.0585, 0.6778)));
    lights += curtain(edges.y - y, 0.62, w0.z, w1.x,
        mat4x3<f32>(vec3<f32>(0.0686, -0.4166, -0.2055), vec3<f32>(0.3527, 1.9217, 1.1816), vec3<f32>(0.4857, -0.3705, 0.2736), vec3<f32>(-0.3705, -0.1347, -0.3608)),
        mat4x3<f32>(vec3<f32>(0.6699, 0.1263, 0.6075), vec3<f32>(-0.8573, -0.6911, -1.1635), vec3<f32>(0.504, 1.4113, 1.0152), vec3<f32>(0.4609, 0.1534, 0.5127)));
    lights += curtain(edges.z - y, 0.55, w1.y, w1.z,
        mat4x3<f32>(vec3<f32>(0.2729, 0.3069, 0.3542), vec3<f32>(0.5654, 1.079, 0.7729), vec3<f32>(-0.0269, -0.2786, -0.0659), vec3<f32>(-0.1781, -0.1073, -0.168)),
        mat4x3<f32>(vec3<f32>(0.1046, -0.5829, -0.2515), vec3<f32>(-0.2844, 0.795, 0.2751), vec3<f32>(0.3203, 0.3162, 0.2779), vec3<f32>(0.4504, 0.4105, 0.5597)));
    c += max(lights, vec3<f32>(0.0)) * fine;

    // The moon itself, a round disc whose edge is as wide as a pixel of the frame drawn.
    let soft = max(fwidth(r), 0.05);
    let disc = clamp((47.4 - r) / soft + 0.5, 0.0, 1.0);
    if disc > 0.0 {
        c = mix(c, face(off / 47.4), disc);
    }
    lit_rough = 1.0;
    lit_metal = 0.0;
    return vec4<f32>(linear(clamp(c / 255.0, vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}
