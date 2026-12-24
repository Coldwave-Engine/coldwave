// The water, and what lies beyond the hall: a morning sky in mist, far hills, an island with a
// ruin, the sun beside it, and the sea from the sky's edge to the hall's drowned floor. One
// matter for two things: a shell that goes with the eye, on which every pixel works out what
// it sees that way (nothing there is lit: sealight.wgsl hands on what this finds); and the
// water itself, as far as the shell. What the water mirrors of the things on the screen is
// the engine's own (`[render] ssr`). But a material can not say what is seen where the
// screen shows nothing, and what the engine falls back on is the bright sky: so `found`
// follows the ray first, and where it meets nothing the sky is worked out here instead, and
// where it goes behind a thing's hidden side it is dark.
//
// `Material`: p0 the sun's own light, p1 how rough the sea is (the slopes' spread), p2 how far
// one sees over the water (metres), p3 how much of this light the picture takes (the lens is
// open for the dark hall); p4, p5 where the island stands (degrees to the right, how many
// times its size); p6, p7 where the sun is seen (degrees to the left, degrees up); p8 the near
// water's swell, p9 how deep it is in the hall; p10 which way the stag faces (radians), p11
// how strongly the stag stirs it as it goes, or, less than nothing, how far its mouth is in it; p12, p13 where the stag stands (x, z), p14, p15 how fast it
// goes (along x, along z).
// The models' base picture is the island and the hills (maker/beyond.py), their occlusion
// picture clouds.
var<private> given: vec3<f32>;                    // light that is there whatever falls on it
var<private> path: vec3<f32>;                     // the sun's path, where the sun reaches

const FAR_ISLAND = vec2<f32>(18.0, 6.0);

fn deg(x: f32) -> f32 {
    return x * 57.29577951;
}

// Towards the sun as it is seen from here: maker/beyond.py says why it is not `view.sun`.
fn seen_sun() -> vec3<f32> {
    let at = numbers()[1].zw / 57.29577951;
    return vec3<f32>(-cos(at.y) * sin(at.x), sin(at.y), -cos(at.y) * cos(at.x));
}

// ---- the sky ----

// The sky's light from the way `d`: maker/beyond.py's `air_light`, the same numbers. The glow
// round the sun is held back with it (p0) while the lens is open for the dark hall.
fn air_light(d: vec3<f32>) -> vec3<f32> {
    let high = deg(asin(clamp(d.y, -1.0, 1.0)));
    let near = deg(acos(clamp(dot(d, seen_sun()), -1.0, 1.0)));
    let low = exp(-max(high, 0.0) / 12.0);
    let base = mix(vec3<f32>(0.105, 0.210, 0.262), vec3<f32>(0.385, 0.490, 0.505), low);
    let side = 0.78 + 0.22 * cos(near / 57.29577951);
    let warm = (0.72 * exp(-near / 16.0) + 1.30 * exp(-near / 4.2)) * mix(0.35, 1.0, clamp(numbers()[0].x / 7.0, 0.0, 1.0));
    return base * side + vec3<f32>(1.0, 0.70, 0.39) * warm;
}

fn cloud(at: vec2<f32>, level: f32) -> vec3<f32> {
    return textureSampleLevel(occlusion_picture, occlusion_sampler, at, level).rgb;
}

// Everything over the sea's edge, one way: `soft` widens the sun and the island's edge (the
// sea sees both through its ripples).
fn over_sea(d: vec3<f32>, t: f32, p: array<vec4<f32>, 2>, soft: f32) -> vec3<f32> {
    let turn = deg(atan2(d.x, -d.z));
    let high = deg(asin(clamp(d.y, -1.0, 1.0)));
    let clear = air_light(d);
    var light = clear;
    // The sun, a pale disc, dimmer where the mist drawn over it is thick.
    let veil = cloud(vec2<f32>(turn * 0.021 + t * 0.0011, high * 0.105), 1.0).r * 0.65 + cloud(vec2<f32>(turn * 0.057 - t * 0.0017, high * 0.31 + 0.4), 1.0).r * 0.35;
    let near = deg(acos(clamp(dot(d, seen_sun()), -1.0, 1.0)));
    let disc = 1.0 - smoothstep(0.42, 0.54 + soft, near);
    light += vec3<f32>(1.0, 0.86, 0.62) * p[0].x * disc * (0.75 + 0.5 * (1.0 - veil));
    // Two far ranges of hills, each paler than the one before it; what stands nearer is
    // darker; the feet of all are gone in the mist that lies on the water.
    let wide = vec2<f32>(turn / 116.0 + 0.5, 1.0 - (high + 1.0) / 7.0);
    let hills = textureSampleLevel(base_picture, paint_sampler, clamp(wide, vec2<f32>(0.001), vec2<f32>(0.999)), soft * 3.0).ba;
    let there = step(abs(wide.x - 0.5), 0.499) * step(abs(wide.y - 0.5), 0.499) * smoothstep(0.1, 1.7, high);
    light = mix(light, clear * vec3<f32>(0.80, 0.84, 0.88), hills.y * there * 0.55);
    light = mix(light, clear * vec3<f32>(0.62, 0.68, 0.74), hills.x * there * 0.75);
    let at = vec2<f32>((turn - p[1].x) / (FAR_ISLAND.x * p[1].y) + 0.5, 1.0 - (high / p[1].y + 1.0) / FAR_ISLAND.y);
    let shape = textureSampleLevel(base_picture, paint_sampler, clamp(at, vec2<f32>(0.001), vec2<f32>(0.999)), soft * 3.0).rg;
    let inside = step(abs(at.x - 0.5), 0.499) * step(abs(at.y - 0.5), 0.499);
    let bank = 0.55 + 1.5 * cloud(vec2<f32>(turn * 0.013 + t * 0.0016, high * 0.05 + 0.2), 2.0).r;
    let lift = smoothstep(0.0, 1.0, max(high, 0.0) / (2.3 * bank * p[1].y));
    let body = clear * (0.34 + 0.34 * shape.g) + vec3<f32>(0.0, 0.012, 0.020);
    light = mix(light, body, shape.r * inside * 0.9 * (0.20 + 0.80 * lift));
    // Mist, in long level banks, that catches the sun.
    let level_ = exp(-max(high, 0.0) / 4.5);
    light *= 1.0 + 0.16 * (veil - 0.5) * (0.35 + level_);
    return light;
}

// ---- the open sea ----

// Its slopes at a place: slow swell and small wind ripples, each let go of before it is finer
// than a pixel can part.
fn slopes(at: vec2<f32>, far: f32, t: f32) -> vec2<f32> {
    let a = cloud(at * vec2<f32>(0.017, 0.026) + vec2<f32>(0.0021, 0.0052) * t, log2(1.0 + far * 0.030)).rg - 0.5;
    let b = cloud(at.yx * vec2<f32>(0.083, 0.061) + vec2<f32>(-0.0091, 0.0062) * t, log2(1.0 + far * 0.16)).rg - 0.5;
    let c = cloud(at * vec2<f32>(0.31, 0.37) + vec2<f32>(0.021, 0.034) * t, log2(1.0 + far * 0.7)).rg - 0.5;
    return a * 0.050 + b * 0.055 + c * 0.040;
}

// The sun's path: how many of the ripples too fine to see lean just so, each a mirror.
fn sun_path(d: vec3<f32>, at: vec2<f32>, far: f32, lean: vec2<f32>, t: f32, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let h = normalize(seen_sun() - d);
    let wants = h.xz / h.y + lean;
    let spread = p[0].y * p[0].y;
    let many = exp(-dot(wants, wants) / (2.0 * spread)) / (6.2831853 * spread);
    let sparkle = mix(0.55 + 0.9 * smoothstep(0.35, 0.75, cloud(at * vec2<f32>(0.55, 0.23) + vec2<f32>(0.05, 0.07) * t, log2(1.0 + far * 0.5)).g), 1.0, smoothstep(40.0, 260.0, far));
    let mirror = 0.02 + 0.98 * pow(1.0 - clamp(dot(-d, h), 0.0, 1.0), 5.0);
    return vec3<f32>(1.0, 0.80, 0.52) * p[0].x * p[0].w * 0.0042 * many * sparkle * mirror / max(-d.y * 4.0, 0.03);
}

// What the sea gives back of the light over it, seen the way `d`: the way that goes, and how
// much of it (w).
fn mirrored(d: vec3<f32>, lean: vec2<f32>, rough: f32) -> vec4<f32> {
    let n = normalize(vec3<f32>(-lean.x, 1.0, -lean.y));
    let r = reflect(d, n);
    let facing = clamp(dot(-d, n) + rough * 0.35, 0.0, 1.0);
    // Of ripples too fine to see, those that lean towards the eye are the ones it sees.
    return vec4<f32>(normalize(vec3<f32>(r.x, max(abs(r.y) + rough * 0.8, 0.004), r.z)), 0.02 + 0.98 * pow(1.0 - facing, 5.0));
}

const DEEP = vec3<f32>(0.010, 0.030, 0.033);
// What is taken for a thing's side that the screen does not show: stone in its own shade.
const SHADE = vec3<f32>(0.0042, 0.0056, 0.0050);

// How far ahead the whole surface at a pixel of the picture is: the engine's `behind`, asked
// of another pixel than this one.
fn ahead_there(at: vec2<f32>) -> f32 {
    let own = pixel;
    pixel = at;
    let far = behind(view.eye.xyz);
    pixel = own;
    return far;
}

// Whether what is at a pixel, so far ahead, is the shell with the sky on it (31 metres off).
fn sky_there(at: vec2<f32>, size: vec2<f32>, far: f32) -> bool {
    let aside = (at / size * 2.0 - 1.0) * vec2<f32>(0.829, 0.4663);
    return far * length(vec3<f32>(aside, 1.0)) > 29.5;
}

// What a mirror ray from the water meets, by the screen's own distances, walked as the
// engine walks it (its ssr.wgsl): x 0 the open sky, 1 a thing the engine's mirror shows, 2 a
// thing's hidden side, 3 what the screen does not know; y how far from the picture's edge.
fn found(world: vec3<f32>, ray: vec3<f32>) -> vec2<f32> {
    let size = vec2<f32>(textureDimensions(ahead_map));
    let a = view.clip * vec4<f32>(world + vec3<f32>(0.0, 0.02, 0.0), 1.0);
    let b = view.clip * vec4<f32>(world + ray * 100.0, 1.0);
    if a.w <= 0.05 || b.w <= 0.05 {
        return vec2<f32>(3.0, 1.0);
    }
    let s0 = (a.xy / a.w * vec2<f32>(0.5, -0.5) + 0.5) * size;
    let s1 = (b.xy / b.w * vec2<f32>(0.5, -0.5) + 0.5) * size;
    let d = s1 - s0;
    var end = 1.0;
    if d.x > 0.0 { end = min(end, (size.x - s0.x) / d.x); }
    if d.x < 0.0 { end = min(end, -s0.x / d.x); }
    if d.y > 0.0 { end = min(end, (size.y - s0.y) / d.y); }
    if d.y < 0.0 { end = min(end, -s0.y / d.y); }
    let first = 1.5 / max(length(d), 2.0);
    let steps = clamp(i32(length(d) * end / 6.0), 6, 40);
    let pace = (end - first) / f32(steps);
    let loose = fract(52.9829189 * fract(dot(floor(pixel), vec2<f32>(0.06711056, 0.00583715))) + 0.61803399 * floor(clock() * 480.0 + 0.5));
    var t = first + pace * loose;
    var before = first;
    var hidden = false;
    // The stag is thin: past it there is sky again, past a rock or a wall more of the same.
    let stag = view.clip * vec4<f32>(more()[1].x, 0.8, more()[1].y, 1.0);
    for (var i = 0; i < steps; i++) {
        let here = 1.0 / mix(1.0 / a.w, 1.0 / b.w, t);
        let kept = ahead_there(s0 + d * t);
        let deep = here - kept;
        // The shell the sky is on is no thing to meet.
        if deep > 0.0 && !sky_there(s0 + d * t, size, kept) {
            if deep < max(max(0.1, 0.02 * kept), abs(here - 1.0 / mix(1.0 / a.w, 1.0 / b.w, before))) {
                // Closed in on, as the engine does: is there a surface, or only the thing's edge
                // behind which the ray went by?
                var low = before;
                var high = t;
                for (var k = 0; k < 5; k++) {
                    let middle = 0.5 * (low + high);
                    if 1.0 / mix(1.0 / a.w, 1.0 / b.w, middle) > ahead_there(s0 + d * middle) { high = middle; } else { low = middle; }
                }
                let at = s0 + d * high;
                let there = 1.0 / mix(1.0 / a.w, 1.0 / b.w, high);
                let shown = ahead_there(at);
                // How high what is shown there stands: out at sea a wave's ray that grazes the
                // next wave has met nothing.
                let ray_up = 0.02 + ray.y * 100.0 * (there - a.w) / max(b.w - a.w, 0.001);
                if world.z < -18.6 && view.eye.y + (ray_up - view.eye.y) * shown / there < 0.04 {
                    before = t;
                    t += pace;
                    continue;
                }
                if there - shown < max(0.1, 0.02 * kept) {
                    // Close by a rock out there the ray meets its black foot, which the screen
                    // shows as a line: the engine would take the pale water beside it.
                    if world.z < -18.6 && length(d) * high < size.y * mix(0.07, 0.12, loose) {
                        return vec2<f32>(2.0, 1.0);
                    }
                    let q = at / size;
                    return vec2<f32>(1.0, min(min(q.x, q.y), min(1.0 - q.x, 1.0 - q.y)));
                }
            }
            hidden = hidden || (deep < 1.6 && (abs(kept - stag.w) > 1.3 || abs((s0.x + d.x * t) / size.x * 2.0 - 1.0 - stag.x / stag.w) * 0.83 * kept > 1.4));
        }
        before = t;
        t += pace;
    }
    if hidden {
        return vec2<f32>(2.0, 1.0);
    }
    // Nothing: out on the sea that is the sky; in the hall only through the great door, or
    // where the picture shows it.
    if world.z < -17.7 || (end >= 1.0 && sky_there(s1, size, ahead_there(s1))) {
        return vec2<f32>(0.0, 1.0);
    }
    let door = world + ray * ((-17.6 - world.z) / min(ray.z, -0.001));
    let under = select(length(vec2<f32>(abs(door.x) + 0.75, door.y - 3.25)) - 3.25, abs(door.x) - 2.5, door.y < 3.25);
    return vec2<f32>(select(3.0, 0.0, under < 0.0), 1.0);
}

// ---- the water near by ----

fn water_cell(p: vec2<f32>, k: f32) -> f32 {
    return chance(vec3<f32>(p.x, k, p.y) / 16.0 + 0.01).x;
}

fn water_noise(p: vec2<f32>, k: f32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(water_cell(i, k), water_cell(i + vec2<f32>(1.0, 0.0), k), u.x), mix(water_cell(i + vec2<f32>(0.0, 1.0), k), water_cell(i + vec2<f32>(1.0, 1.0), k), u.x), u.y);
}

fn swell(at: vec2<f32>, t: f32) -> f32 {
    let a = water_noise(at * 0.75 + vec2<f32>(0.10, 0.09) * t, 1.0);
    let b = water_noise(at * mat2x2<f32>(1.5, 1.1, -1.1, 1.5) + vec2<f32>(-0.12, 0.11) * t, 5.0);
    let c = water_noise(at * mat2x2<f32>(4.1, -2.3, 2.3, 4.1) + vec2<f32>(0.20, 0.22) * t, 9.0);
    return a + b * 0.40 + c * 0.10;
}

// Rings, one after another, each round where the stag was as it began.
fn rings(at: vec2<f32>, t: f32) -> vec2<f32> {
    let stag = more()[1];
    var sum = vec2<f32>(0.0);
    for (var k = 0; k < 8; k++) {
        let age = (fract(t / 0.46) + f32(k)) * 0.46;
        let d = at - stag.xy + stag.zw * age;
        let r = max(length(d), 0.02);
        let q = (r - 0.40 * age) / 0.15;
        sum += d / r * cos(q * 3.6) * exp(-q * q) * exp(-age * 0.75) * smoothstep(0.0, 0.3, age) / (1.0 + 0.5 * r);
    }
    return sum * abs(more()[0].w);
}

// Where it stands the water is drawn up a little at each leg.
fn at_its_legs(at: vec2<f32>) -> vec2<f32> {
    let q = more();
    let ahead_ = vec2<f32>(cos(q[0].z), -sin(q[0].z));
    let aside = vec2<f32>(-ahead_.y, ahead_.x);
    let still = 1.0 - smoothstep(0.0, 0.5, length(q[1].zw));
    // The place it is handed is its mouth's while it drinks, its fore legs apart then.
    let drinks = clamp(q[0].w / -0.030, 0.0, 1.0);
    let legs = array<vec2<f32>, 4>(mix(vec2<f32>(0.27, 0.13), vec2<f32>(0.57, 0.12), drinks), mix(vec2<f32>(0.46, -0.12), vec2<f32>(0.23, -0.12), drinks), vec2<f32>(-0.52, 0.12), vec2<f32>(-0.73, -0.12));
    var sum = vec2<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let d = at - q[1].xy + ahead_ * (drinks - legs[k].x) - aside * legs[k].y;
        let r = max(length(d), 0.01);
        sum -= d / r * 0.30 * (1.0 - smoothstep(0.022, 0.075, r));
    }
    return sum * still;
}

// The floor under the water: slabs, their joints, and what has sunk.
fn drowned(at: vec2<f32>) -> vec3<f32> {
    let row = floor(at.y / 0.82);
    let x = at.x / 1.15 + 0.5 * fract(row * 0.5) + 0.31 * water_cell(vec2<f32>(row, 0.0), 31.0);
    let slab = vec2<f32>(fract(x), fract(at.y / 0.82));
    let own = water_cell(vec2<f32>(floor(x), row), 33.0);
    let edge = min(min(slab.x, 1.0 - slab.x) * 1.15, min(slab.y, 1.0 - slab.y) * 0.82);
    let silt = water_noise(at * 0.7, 35.0) * 0.6 + water_noise(at * 2.6, 37.0) * 0.3 + water_noise(at * 9.0, 39.0) * 0.1;
    let grain = water_noise(at * 21.0, 41.0);
    let stone = vec3<f32>(0.115, 0.118, 0.092) * (0.65 + 0.6 * own) * (0.7 + 0.6 * grain);
    let mud = vec3<f32>(0.050, 0.052, 0.026) * (0.7 + 0.6 * grain);
    return mix(stone, mud, smoothstep(0.42, 0.66, silt)) * mix(0.35, 1.0, smoothstep(0.01, 0.05, edge));
}

// The water here: what is seen through it, lit as any thing.
fn water(world: vec3<f32>, d: vec3<f32>, far: f32, t: f32, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let q = more()[0];
    let here = world.xz;
    let slow = t * 0.45;
    let e = 0.03;
    let calm = mix(0.30, 1.0, water_noise(here * 0.21 + 4.0, 13.0));
    let h = swell(here, slow);
    let slope = vec2<f32>(swell(here + vec2<f32>(e, 0.0), slow) - h, swell(here + vec2<f32>(0.0, e), slow) - h) / e;
    let out = smoothstep(-14.0, -21.0, here.y);
    let wild = slopes(here, far, t);
    let bent = slope * q.x * calm * (1.0 - out) + wild * mix(0.05, 1.0, out) + rings(here, t) + at_its_legs(here);
    // In the hall the mirror is a little soft: each moment of a pixel looks a hair aside.
    let moment = floor(t * 480.0 + 0.5);
    let grain = fract(52.9829189 * fract(dot(floor(pixel), vec2<f32>(0.00583715, 0.06711056))) + 0.61803399 * moment);
    let other = fract(52.9829189 * fract(dot(floor(pixel), vec2<f32>(0.06711056, 0.00583715))) + 0.75487767 * moment);
    let n = normalize(vec3<f32>(-bent.x, 1.0, -bent.y) + vec3<f32>(grain - 0.5, 0.0, other - 0.5) * 0.007 * (1.0 - out));
    lit_normal = n;
    path = sun_path(d, here, far, bent + wild * 0.6 * (1.0 - out), t, p);

    // Down to the floor: the line of sight bent as water bends it.
    let down = refract(d, n, 0.75);
    let way = q.y / max(-down.y, 0.2);
    let bed = here + down.xz * way;
    let taken = exp(-vec3<f32>(1.55, 0.72, 1.10) * way * mix(1.7, 9.0, smoothstep(-18.6, -20.5, here.y)));
    let murk = vec3<f32>(0.0070, 0.0125, 0.0080);
    let below = drowned(bed + slope * 0.05) * taken + murk * (1.0 - taken);

    // Dust and pollen that the stillness has gathered, drawn out by what drift there is.
    let drift = here + 0.6 * vec2<f32>(water_noise(here * 0.45, 21.0), water_noise(here * 0.45 + 9.0, 23.0));
    let streak = water_noise(drift * vec2<f32>(1.5, 0.5), 17.0) * 0.6 + water_noise(drift * vec2<f32>(4.3, 1.7), 19.0) * 0.4;
    let speck = water_noise(here * 61.0, 27.0) * 0.6 + water_noise(here * 23.0, 29.0) * 0.4;
    let skin = 0.25 * (1.0 - out) * smoothstep(0.55, 0.85, streak) * smoothstep(0.55, 0.85, speck);

    // What it mirrors: the engine's own where the ray meets a thing, and here all else.
    let mirror = mirrored(d, bent, p[0].y * mix(0.1, 1.0, out));
    let meets = found(world, reflect(d, n));
    lit_metal = 0.0;
    let base = mix(below, vec3<f32>(0.16, 0.16, 0.10), skin);
    path *= (1.0 - skin) * select(1.0, 0.0, meets.x > 0.5);
    given = DEEP * p[0].w * (1.0 - mirror.w) * out;
    if meets.x > 0.5 && meets.x < 1.5 && grain < smoothstep(0.0, 0.08, meets.y) {
        lit_rough = mix(0.035, 0.5, skin);
        return base;
    }
    let over = select(SHADE, over_sea(mirror.xyz, t, p, mix(0.05, 0.35, out)) * p[0].w, meets.x < 0.5);
    given += over * mirror.w * (1.0 - skin);
    lit_rough = 1.0;
    return base * (1.0 - mirror.w) * (1.0 - out);
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let t = clock();
    let d = normalize(world - view.eye.xyz);
    lit_rough = 1.0;
    lit_metal = 1.0;
    given = vec3<f32>(0.0);
    path = vec3<f32>(0.0);
    if d.y >= 0.0 {
        given = over_sea(d, t, p, 0.0) * p[0].w;
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let far = min(view.eye.y / max(-d.y, 0.00002), 60000.0);
    let at = view.eye.xz + d.xz * far;
    var base = vec3<f32>(0.0);
    if origin.y < 0.3 {
        base = water(world, d, far, t, p);
    } else {
        let lean = slopes(at, far, t);
        let mirror = mirrored(d, lean, p[0].y);
        given = (over_sea(mirror.xyz, t, p, 0.35) * mirror.w + DEEP * (1.0 - mirror.w)) * p[0].w + sun_path(d, at, far, lean, t, p);
    }
    // And the mist over it, to the sky's edge.
    let edge = air_light(normalize(vec3<f32>(d.x, 0.004, d.z))) * p[0].w;
    let clear = exp(-far / p[0].z);
    let open_ = smoothstep(-17.5, -24.0, at.y);
    given = mix(given, edge, (1.0 - clear) * open_);
    path *= mix(1.0, clear, open_);
    return vec4<f32>(base, 1.0);
}
