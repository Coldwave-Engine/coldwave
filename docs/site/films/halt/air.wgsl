// What the air holds: the great lamp's beam through the falling snow, the glow round every
// lamp, the engine's smoke and steam, and the powder its plough throws. Worked out along
// each pixel's line of sight as far as the first whole surface behind it (`behind`).
//
// Steam is puffs: each let go at a time of its own from where the train was then, so where
// every puff is now is a sum of `clock()` and nothing is kept. The first loop finds the few
// a line of sight meets, the second walks through them.
//
// `Material` (director.luau writes them): p0..p2 the eye, p3 the tangent of half its view;
// p4..p6 the way it looks, p7 the great lamp's strength; p8..p10 the platform's lamp, p11
// its strength; p12 where the train's front stops (z), p13 how hard it brakes, p14 when it
// stands (seconds), p15 how much steam there is.
// `picture_0`: a number of its own in every texel, green being red (37, 17) texels on, so
// that one reading between two texels is noise in three dimensions (art/grain.png).
const TRACK: f32 = 2.75;
const RAIL: f32 = -0.75;
const MOST: u32 = 40u;
const STREAM: f32 = 0.13 / 3.0;
const COLD: vec3<f32> = vec3<f32>(0.078, 0.122, 0.196);
const SOOT: vec3<f32> = vec3<f32>(0.072, 0.098, 0.138);
const WARM: vec3<f32> = vec3<f32>(1.0, 0.56, 0.22);
const BEAM: vec3<f32> = vec3<f32>(1.0, 0.80, 0.54);

var<private> radiance_: vec3<f32>;
var<private> found: array<vec4<f32>, 40>;
var<private> thick: array<vec2<f32>, 40>;
var<private> clear: f32;

fn noise3(x: vec3<f32>) -> f32 {
    let i = floor(x);
    var f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    let rg = textureSampleLevel(picture_0, picture_sampler, (i.xy + vec2<f32>(37.0, 17.0) * i.z + f.xy + 0.5) / 256.0, 0.0).rg;
    return mix(rg.x, rg.y, f.z);
}

// The train's front and its speed `t` seconds in.
fn front(t: f32, m: Numbers2) -> f32 {
    let left = max(m.stands - t, 0.0);
    return m.stops - 0.5 * m.brakes * left * left;
}

struct Numbers2 { stops: f32, brakes: f32, stands: f32, steam: f32 }

// A puff: where it is and how wide; how thick a metre of it is; how far the air has torn it.
struct Puff { at: vec4<f32>, thick: f32, torn: f32 }

fn smoke(i: f32, a: f32, born: f32, m: Numbers2) -> Puff {
    let own = chance(vec3<f32>(i, 1.0, 0.0) / 16.0 + 0.02);
    let fast = m.brakes * max(m.stands - born, 0.0);
    let z = front(born, m) - 0.86;
    let rise = 1.7 * (1.0 - exp(-a * 2.6)) + 0.50 * a;
    let on = fast * (1.0 - exp(-a * 1.7)) / 1.7;
    let at = vec3<f32>(TRACK - 0.30 * a - 0.06 * a * a, RAIL + 3.96 + rise, z + on + 0.10 * a) + (own.xyz - 0.5) * vec3<f32>(0.85, 0.75, 0.90) * pow(a, 0.8);
    // No two of a size, so that the column breaks up where it bends.
    let wide = (0.21 + 0.78 * pow(a, 0.62)) * mix(1.0, 0.66 + 0.74 * own.w, smoothstep(0.15, 1.0, a));
    // It comes in beats, four to a turn of the wheels, and thinly once the engine stands.
    let beat = 0.30 + 0.70 * abs(sin(3.14159 * front(born, m) / 1.04 + 0.4));
    let much = (0.42 + 0.58 * smoothstep(0.0, 4.0, fast)) * beat;
    return Puff(vec4<f32>(at, wide), much * 8.6 * pow(0.24 / wide, 1.42) * smoothstep(6.2, 1.8, a) * smoothstep(0.0, 0.06, a), smoothstep(0.3, 5.0, a));
}

// Most of it from the cylinders' cocks, some from under the wheels: along the ground first,
// then up in wisps.
fn drains(i: f32, a: f32, born: f32, side: f32, m: Numbers2) -> Puff {
    let own = chance(vec3<f32>(i, 5.0, side) / 16.0 + 0.02);
    let fast = m.brakes * max(m.stands - born, 0.0);
    let run = (1.0 - exp(-a * 1.9)) / 1.9;
    let z = front(born, m) - 0.52 - 4.6 * own.w * own.w * own.w;
    let jet = 1.0 - 0.75 * own.w * own.w;
    let way = vec3<f32>(side * (1.6 + 4.6 * own.x) * jet, 0.0, (4.6 * own.y - 0.8) * jet + 0.7 * fast);
    let lift = 0.66 * (1.0 - exp(-a * 2.6)) + 0.075 * a * a * (0.15 + 1.6 * own.z) + (own.z - 0.5) * 0.35 * run;
    let at = vec3<f32>(TRACK + side * 1.10, RAIL + 0.46, z) + way * run + vec3<f32>(-0.22 * a, lift, 0.16 * a);
    let wide = 0.15 + 0.52 * pow(a, 0.60);
    let since = born - (m.stands - 2.6);
    let lets = smoothstep(0.0, 0.5, since) * (0.62 + 0.38 * smoothstep(3.8, 1.8, since)) * (0.72 + 0.28 * sin(born * 11.0));
    return Puff(vec4<f32>(at, wide), lets * 6.4 * pow(0.18 / wide, 1.5) * smoothstep(4.6, 1.6, a) * smoothstep(0.0, 0.05, a), smoothstep(-0.2, 2.4, a));
}

// What the plough throws: up and out to both sides, along with the train and then left behind.
fn powder(i: f32, a: f32, born: f32, side: f32, m: Numbers2) -> Puff {
    let own = chance(vec3<f32>(i, 9.0, side) / 16.0 + 0.02);
    let fast = m.brakes * max(m.stands - born, 0.0);
    let run = (1.0 - exp(-a * 1.5)) / 1.5;
    let at = vec3<f32>(TRACK + side * (0.55 + 0.7 * own.w), RAIL + 0.22, front(born, m) + 0.30)
        + vec3<f32>(side * (0.7 + 1.5 * own.x) * (0.3 + 0.13 * fast), (0.5 + 1.3 * own.y) * (0.25 + 0.12 * fast), (0.55 + 0.30 * own.z) * fast) * run
        - vec3<f32>(0.0, 0.30 * a * a, 0.0);
    let wide = 0.30 + 0.80 * pow(a, 0.7);
    return Puff(vec4<f32>(at, wide), 1.9 * smoothstep(1.0, 9.0, fast) * pow(0.3 / wide, 1.4) * smoothstep(2.1, 0.5, a) * smoothstep(0.0, 0.08, a), smoothstep(-1.2, 2.0, a));
}

// The great lamp at a place: how much of it gets there. A heart with an edge, so that from
// beside it a cone is seen, and a faint skirt round that; wider as the train comes near.
const AXIS: vec3<f32> = vec3<f32>(0.0, -0.035977, 0.999353);
var<private> near_: f32;

fn beam(at: vec3<f32>, lamp: vec3<f32>) -> f32 {
    let to = at - lamp;
    let d = length(to);
    let c = dot(to, AXIS) / max(d, 0.001);
    let heart = smoothstep(mix(0.9935, 0.980, near_), mix(0.9990, 0.9960, near_), c);
    return (0.10 * smoothstep(0.90, 0.995, c) + 0.90 * heart) / (0.30 + d * 0.80 + d * d * 0.055);
}

fn onward(c: f32, g: f32) -> f32 {
    return (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * c, 1.5);
}

struct Lamps { small: vec3<f32>, small_strong: f32, great: vec3<f32>, great_strong: f32 }

// Noise in three sizes, each left out where it is finer than the picture shows.
fn torn_air(at: vec3<f32>, far: f32, fine: f32) -> f32 {
    let pixel_ = far * 0.00058;
    let seen = smoothstep(vec4<f32>(1.2), vec4<f32>(3.4), vec4<f32>(0.71, 0.30, 0.125, 0.052) / pixel_);
    let much = mix(vec4<f32>(0.50, 0.29, 0.14, 0.07), vec4<f32>(0.26, 0.34, 0.25, 0.15), fine);
    // The large swirls pull the small ones along.
    let big = noise3(at * 1.4);
    let pulled = at + (big - 0.5) * vec3<f32>(0.42, 0.30, -0.36);
    let four = vec4<f32>(big, noise3(pulled * 3.3 + 5.0), noise3(pulled * 8.0 + 11.0), noise3(pulled * 19.0 + 3.0));
    return dot(mix(vec4<f32>(0.5), four, seen), much);
}

// Beyond the last firs of the platform the snow falls thicker than the engine's even fog
// has it: what of a thing is lost in that, so that the line is empty until a glow comes.
fn veil_(away: f32) -> f32 {
    return 1.0 - exp(-0.034 * max(away - 50.0, 0.0));
}

// Along a line of sight through the puffs of kinds `a` up to `b`: the light they send the
// eye; what is left of what lies behind them goes into `clear`.
fn walked(eye: vec3<f32>, ray: vec3<f32>, end: f32, t: f32, dither: f32, a_: i32, b_: i32, m: Numbers2, lamps: Lamps) -> vec3<f32> {
    var count = 0u;
    var from_ = 1000.0;
    var until = 0.0;
    for (var kind = a_; kind < b_; kind++) {
        let every = select(select(0.07, 0.10, kind < 3), 0.13, kind == 0);
        let life = select(select(2.1, 4.6, kind < 3), 6.2, kind == 0);
        let last = floor(t / every);
        let many = i32(life / every);
        // Smoke leaves the chimney as a stream that swells, not as balls: for its first half
        // second there are two puffs more between every two, which hand over to the others.
        let last_ = floor(t / STREAM);
        let more_ = select(0, i32(0.7 / STREAM), kind == 0);
        for (var k = 0; k < many + more_; k++) {
            let between = k >= many;
            let i = select(last - f32(k), last_ - f32(k - many), between);
            if between && fract(i / 3.0 + 0.1) < 0.2 { continue; }
            let born = i * select(every, STREAM, between);
            let a = max(t - born, 0.0);
            if born < 0.0 { continue; }
            var one_: Puff;
            if kind == 0 {
                one_ = smoke(i + select(0.0, 4096.0, between), a, born, m);
                let alone = smoothstep(0.20, 0.70, a);
                one_.thick *= select(mix(0.36, 1.0, alone), 0.36 * (1.0 - alone), between);
            }
            else if kind == 1 { one_ = drains(i, a, born, -1.0, m); }
            else if kind == 2 { one_ = drains(i, a, born, 1.0, m); }
            else if kind == 3 { one_ = powder(i, a, born, -1.0, m); }
            else { one_ = powder(i, a, born, 1.0, m); }
            if one_.thick < 0.004 { continue; }
            let c = one_.at.xyz - eye;
            let b = dot(c, ray);
            let q = one_.at.w * one_.at.w - (dot(c, c) - b * b);
            if q <= 0.0 { continue; }
            let r = sqrt(q);
            if b + r < 0.0 || b - r > end { continue; }
            if count < MOST {
                found[count] = one_.at;
                thick[count] = vec2<f32>(one_.thick, one_.torn);
                count += 1u;
                from_ = min(from_, max(b - r, 0.0));
                until = max(until, min(b + r, end));
            }
        }
    }
    var out = vec3<f32>(0.0);
    if count == 0u || until <= from_ { return out; }
    let before = clear;
    var deep = 0.0;
    // Steps of one length, counted from the eye and not from the first puff: a picture's
    // eight moments then look at eight different places, however the puffs move meanwhile.
    let long = 0.08 * exp2(ceil(log2(max((until - from_) / 3.84, 1.0))));
    let first = floor(from_ / long);
    let steps = i32(ceil(until / long) - first);
    let shade = select(1.0, 0.84, a_ == 0);
    for (var i = 0; i < steps; i++) {
        let s = (first + f32(i) + dither) * long;
        if s < from_ || s > end { continue; }
        let at = eye + ray * s;
        var cover = 0.0;
        var full = 0.0;
        var torn = 0.0;
        var size = 0.0;
        var above = 0.0;
        for (var k = 0u; k < count; k++) {
            let q = (at - found[k].xyz) / found[k].w;
            let r2 = dot(q, q);
            if r2 >= 1.0 { continue; }
            let body = (1.0 - r2) * (1.0 - r2);
            cover += body;
            full += body * thick[k].x;
            torn += body * thick[k].x * thick[k].y;
            size += body * thick[k].x * found[k].w;
            above += body * thick[k].x * q.y;
        }
        if full <= 0.002 { continue; }
        torn /= full;
        size /= full;
        above /= full;
        let fine = smoothstep(1.1, 0.25, size);
        let drift = at - vec3<f32>(-0.30, 0.42, 0.30) * t;
        let n = torn_air(drift, s, fine);
        let whole = 1.0 - exp(-cover * 2.4);
        let edge = whole + (n - 0.5) * mix(1.1, 2.1, torn) - mix(0.24, 0.74, torn);
        let dense = full * smoothstep(0.0, 0.36, edge) * m.steam;
        if dense <= 0.001 { continue; }
        // Brighter where it swells toward the light, dimmer where more of it lies before.
        let to_small = lamps.small - at;
        let to_great = lamps.great - at;
        let ahead = select(step(0.0, to_great.z * -1.0 + 0.2) * lamps.great_strong * 0.25, 0.45 * lamps.great_strong, a_ == 0);
        let lean = normalize(normalize(to_small) * lamps.small_strong * 1.2 / (0.5 + 0.12 * dot(to_small, to_small)) + vec3<f32>(-0.15, 0.55, 0.25) + normalize(to_great) * ahead);
        let relief = clamp(1.0 + (n - torn_air(drift + lean * mix(0.20, 0.09, fine), s, fine)) * 5.0 + 0.35 * above, 0.22, 2.1);
        let c = dot(normalize(to_great), ray);
        var sky = select(COLD * 0.92, SOOT, a_ == 0) * shade * mix(0.42, 1.0, clamp(0.55 + 0.6 * above, 0.0, 1.0)) * mix(1.0, relief, 0.75);
        if a_ == 0 {
            // Soot and shade at its rim; the fire's red at the chimney; and from below what
            // the great lamp's own light, thrown about by the snow, sends up.
            sky *= mix(0.52, 1.0, smoothstep(0.05, 0.75, edge));
            let mouth = at - vec3<f32>(TRACK, RAIL + 4.25, lamps.great.z - 1.02);
            sky += WARM * vec3<f32>(1.0, 0.88, 0.60) * 0.15 / (dot(mouth, mouth) + 0.14) * relief;
            sky += BEAM * lamps.great_strong * 0.115 / (dot(to_great, to_great) + 1.9) * mix(1.0, 0.35, clamp(0.5 + above, 0.0, 1.0)) * relief;
        } else {
            sky = sky * 1.25 + BEAM * lamps.great_strong * 0.10 / (dot(to_great, to_great) + 3.0) * relief;
        }
        let by_great = BEAM * lamps.great_strong * 0.40 * beam(at, lamps.great) * (0.30 + 0.30 * onward(c, 0.45)) * relief;
        let by_small = WARM * lamps.small_strong * 0.52 * mix(1.0, 0.30, smoothstep(0.10, -0.35, to_small.y)) / (dot(to_small, to_small) + 0.35) * relief;
        let left = exp(-dense * long);
        out += clear * (1.0 - left) * (sky + by_great + by_small);
        deep += clear * (1.0 - left) * s;
        clear *= left;
        if clear < 0.01 { break; }
    }
    // It stands in the same air as the train (the engine's `sky_fog`), at the place where most
    // of it was met; beyond that the veil hides it, before the pale sky as before the firs.
    var covers = before - clear;
    if covers <= 0.0001 { return vec3<f32>(0.0); }
    let away = deep / covers;
    let seen = pow(1.0 - veil_(away), 2.0);
    clear = before - covers * seen;
    return sky_fog(out / covers, eye + ray * away) * covers * seen;
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    radiance_ = vec3<f32>(0.0);
    lit_rough = 1.0;
    lit_metal = 1.0;
    let gap = behind(world);
    if gap <= 0.0 { return vec4<f32>(0.0); }
    let more_ = more();
    let m = Numbers2(more_[1].x, more_[1].y, more_[1].z, more_[1].w);
    let t = clock();
    let eye = p[0].xyz;
    let to = world - eye;
    let along = length(to);
    let ray = to / along;
    let end = min(along * (1.0 + min(gap, 400.0) / max(dot(to, p[1].xyz), 0.001)), 170.0);
    // Where in each step a pixel looks: its own place, and an eighth further each moment, so
    // that a picture's eight moments look everywhere once.
    let dither = fract(52.9829189 * fract(dot(floor(pixel), vec2<f32>(0.06711056, 0.00583715))) + t * 60.0);

    let head = vec3<f32>(TRACK, RAIL + 3.60, front(t, m) + 0.16);
    let strong = p[1].w;
    near_ = pow(clamp(1.0 - (-front(t, m) - 9.0) / 72.0, 0.0, 1.0), 3.0);

    // ---- the beam, looked at closest round the lamp itself ----
    var light_ = vec3<f32>(0.0);
    let to_head = head - eye;
    let nearest = dot(to_head, ray);
    let off = max(sqrt(max(dot(to_head, to_head) - nearest * nearest, 0.0)), 0.05);
    let a0 = atan2(0.0 - nearest, off);
    let a1 = atan2(end - nearest, off);
    if strong > 0.0 && a1 > a0 {
        let steps = 30;
        var sum = 0.0;
        for (var i = 0; i < steps; i++) {
            let a = mix(a0, a1, (f32(i) + dither) / f32(steps));
            let s = nearest + off * tan(a);
            let at = eye + ray * s;
            let to_at = at - head;
            let d2 = max(dot(to_at, to_at), 0.0001);
            let veil = 0.25 + 1.05 * noise3(at * vec3<f32>(0.50, 0.62, 0.34) + vec3<f32>(0.42 * t, 0.75 * t, 0.0)) + 0.45 * noise3(at * vec3<f32>(1.7, 2.1, 1.1) + vec3<f32>(1.3 * t, 2.2 * t, 0.0));
            let c = dot(to_at, -ray) / sqrt(d2);
            sum += beam(at, head) * (off * off + (s - nearest) * (s - nearest)) * veil * (0.050 * onward(c, 0.70) + 0.30) * exp(-0.013 * (s + sqrt(d2)));
        }
        light_ += BEAM * strong * 0.105 * sum * (a1 - a0) / (f32(steps) * off);
        // Light that has met many flakes on its way: an aureole, wide and soft.
        let far = length(to_head);
        let angle = acos(clamp(dot(ray, to_head / far), -1.0, 1.0));
        let facing = smoothstep(0.90, 0.999, dot(-to_head / far, AXIS));
        let before = clamp(end / far, 0.0, 1.0);
        light_ += BEAM * strong * before * before * (0.10 + 0.90 * facing) * exp(-0.022 * far) * (0.0032 * exp(-angle / 0.045) + 0.0011 * exp(-angle / 0.17)) * smoothstep(1.0, 18.0, far);
    }

    // ---- the platform's lamp and the windows, in closed form ----
    let lamps = array<vec4<f32>, 3>(vec4<f32>(more_[0].xyz, more_[0].w), vec4<f32>(-4.30, 1.62, -6.32, 0.34), vec4<f32>(-2.42, 1.62, -7.72, 0.30));
    for (var k = 0; k < 3; k++) {
        let lamp = lamps[k].xyz - eye;
        let near = dot(lamp, ray);
        let o2 = max(dot(lamp, lamp) - near * near, 0.0);
        let core = select(0.30, 0.13, k == 0);
        let h = sqrt(o2 + core * core);
        let glow = (atan((end - near) / h) + atan(near / h)) / h;
        let edge = clamp(1.0 - o2 / 9.0, 0.0, 1.0);
        // Under its shade the lamp lights the air; over it, hardly.
        let below = (eye.y + ray.y * near) - lamps[k].y;
        let shade = select(1.0, mix(1.0, 0.45, smoothstep(-0.05, 0.45, below)), k == 0);
        light_ += WARM * lamps[k].w * 0.0105 * glow * edge * edge * edge * shade;
    }

    // ---- the smoke, the drains' steam, the powder: the nearer first ----
    clear = 1.0;
    var steam_ = vec3<f32>(0.0);
    let own_ = Lamps(more_[0].xyz, more_[0].w, head, strong);
    let first_smoke = eye.z - front(t, m) < 4.0;
    for (var k = 0; k < 2; k++) {
        let smoke_ = (k == 0) == first_smoke;
        steam_ += walked(eye, ray, end, t, dither, select(1, 0, smoke_), select(5, 1, smoke_), m, own_);
        if clear < 0.01 { break; }
    }
    let lost = select(0.0, veil_(end), gap < 400.0);
    // Most of the lit air is before the smoke, which the train leaves behind it.
    radiance_ = steam_ + sky_air(ray) * clear * lost + light_ * mix(clear, 1.0, 0.75);
    return vec4<f32>(0.0, 0.0, 0.0, clamp(1.0 - clear * (1.0 - lost), 0.0, 0.985));
}
