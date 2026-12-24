// Owns the light lamps give the fog (`Light.fog`), in the modules of a game that asks for it
// alone (`fog_light.rs`): every pixel's fog, the sky's among them, ends in it. Twin:
// lit/fog_light.rs.
//
// Fog sends some of a lamp's light on to the eye from all along the ray. From one place on it
// comes the lamp's light there, times a quarter of how thick the fog is there (fog that sends
// light every way alike sends a quarter of what a white surface facing the lamp does), times
// what the fog and air before it let through.
//
// A lamp's light in the fog thins by the square of the distance, as real light does, so it is
// a glow round the lamp and a beam that starts at a spot. Surfaces are lit by one less the
// distance over the range, squared, which is hardly less a metre off than at the lamp: by that
// alone the fog would be stained as wide as the range, with no glow anywhere. It ends at the
// range as theirs does, and is as much light in all.
//
// The lamp's light is summed along the ray in closed form. The rest changes slowly, and is
// taken where that sum has its middle, in closed form too. No steps, no noise and nothing
// kept, so the first picture is the last. The ray ends at the surface it meets; no other wall
// stops the light.

// A ray through the fog: where it starts, the way it goes (one long), and from how far along
// it to how far.
struct FogRay {
    start: vec3<f32>,
    way: vec3<f32>,
    ends: vec2<f32>,
}

// How far along a ray that meets nothing goes on.
const FOG_NO_END: f32 = 1000000000.0;
// How large a lamp is, a share of its range: from nearer than that its light is no stronger.
const FOG_LAMP_SIZE: f32 = 0.015625;

// The view's ray to `world`: from the eye, or with no perspective from beside it the way it
// looks. It begins at the view's near end, which in a flat mirror's view is the mirror, and
// no nearer than the Sky's fog does.
fn fog_ray(world: vec3<f32>) -> FogRay {
    // How far past the near end a place is: clip w less clip z.
    let past = vec4<f32>(view.clip[0].w, view.clip[1].w, view.clip[2].w, view.clip[3].w)
        - vec4<f32>(view.clip[0].z, view.clip[1].z, view.clip[2].z, view.clip[3].z);
    let flat = all(vec3<f32>(view.clip[0].w, view.clip[1].w, view.clip[2].w) == vec3<f32>(0.0));
    let off = world - view.eye.xyz;
    let ahead = select(off, past.xyz, flat);
    let way = ahead / max(length(ahead), 0.000001);
    let far = dot(off, way);
    let start = world - way * far;
    let near = -dot(past, vec4<f32>(start, 1.0)) / max(dot(past.xyz, way), 0.000001);
    return FogRay(start, way, vec2<f32>(max(near, view.sky[3].w), far));
}

// The sum of (1 - distance / range)^2 / distance^2 from `a` to `b` along a ray that passes the
// lamp at the root of `near2`, the lamp's size in it, both counted from where it is nearest; and
// that sum's moment about there.
fn fog_lamp_sum(a: f32, b: f32, near2: f32, range: f32) -> vec2<f32> {
    let near = sqrt(near2);
    let da = sqrt(near2 + a * a);
    let db = sqrt(near2 + b * b);
    // Each end and its distance, summed another way where the end is under 0 and they cancel.
    let qa = select(near2 / (da - a), a + da, a > 0.0);
    let qb = select(near2 / (db - b), b + db, b > 0.0);
    let sum = atan2(near * (b - a), near2 + a * b) / near - (2.0 * log(qb / qa) - (b - a) / range) / range;
    let moment = log(db / da) - (db - da) * (2.0 - 0.5 * (da + db) / range) / range;
    return vec2<f32>(sum, moment);
}

// The part from `ends.x` to `ends.y` that is inside a spot's cone, none where it ends before it
// starts: where `off + turn * s`, how far along the spot's way the ray is at `s`, is at least
// `outer` (over 0) of its distance from the lamp.
fn fog_in_cone(ends: vec2<f32>, h2: f32, off: f32, turn: f32, outer: f32) -> vec2<f32> {
    let none = vec2<f32>(1.0, 0.0);
    let slant = turn * turn - outer * outer;
    let steep = select(slant, 0.000001, abs(slant) < 0.000001);
    let inside = off * off + h2 * steep;
    if inside <= 0.0 {
        return none;
    }
    // Where the ray crosses the cone and the one behind the lamp, neither place by a
    // difference that cancels.
    let root = outer * sqrt(inside);
    let sum = -off * turn - select(-root, root, off * turn >= 0.0);
    let one = sum / steep;
    let two = (off * off - outer * outer * h2) / sum;
    let low = min(one, two);
    let high = max(one, two);
    if steep < 0.0 {
        // In at one side and out at the other, of this cone or the one behind.
        return select(none, vec2<f32>(max(ends.x, low), min(ends.y, high)), off + turn * 0.5 * (low + high) > 0.0);
    }
    // In at a side, and out where the lamp's reach ends.
    return select(vec2<f32>(ends.x, min(ends.y, low)), vec2<f32>(max(ends.x, high), ends.y), turn > 0.0);
}

// What the fog `s` along `ray` sends on of each unit of light a unit of it holds, and lets
// through to where the ray begins.
fn fog_sends(ray: FogRay, s: f32) -> f32 {
    let begin = ray.ends.x;
    if view.haze.z > 1.5 {
        // The `Fog` part's, thicker the farther off it is: exp(-(density * distance)^2).
        let thick = view.haze.x * view.haze.x;
        return 0.5 * thick * s * exp(thick * (begin * begin - s * s));
    }
    // The Sky's, thinning by e each height up: `ground_fog`'s sum, from where the ray begins.
    let height = max(view.sky[5].w, 0.01);
    let first = view.sky[4].w * exp(min(-(ray.start.y + ray.way.y * begin) / height, 80.0));
    let thick = view.sky[4].w * exp(min(-(ray.start.y + ray.way.y * s) / height, 80.0));
    let rise = ray.way.y / height;
    var depth = first * (s - begin);
    if abs(rise * (s - begin)) > 0.0001 {
        depth = (first - thick) / rise;
    }
    var sent = 0.25 * thick * exp(-min(depth, 80.0));
    // And its haze, which a physical sky has none of.
    if view.haze.z > 0.5 && view.atmosphere.x < 0.5 {
        let t = clamp((s - view.haze.x) / max(view.haze.y - view.haze.x, 0.0001), 0.0, 1.0);
        sent *= 1.0 - t * t * (3.0 - 2.0 * t);
    }
    return sent;
}

// The light `lamp` gives the fog along `ray`, `amount` times what fog that thick sends on;
// last, how bright that is times how far along the ray it has its middle.
fn lamp_in_fog(lamp: Light, amount: f32, ray: FogRay) -> vec4<f32> {
    let range = lamp.at.w;
    let to = lamp.at.xyz - ray.start;
    let along = dot(to, ray.way);
    // From the lamp to where the ray is nearest it.
    let off = ray.way * along - to;
    // A ray through the lamp itself is taken a thousandth of its range beside it.
    let h2 = max(dot(off, off), range * range * 0.000001);
    let near2 = h2 + range * range * FOG_LAMP_SIZE * FOG_LAMP_SIZE;
    let short = range * range - near2;
    if amount <= 0.0 || short <= 0.0 {
        return vec4<f32>(0.0);
    }
    let half = sqrt(short);
    var part = vec2<f32>(max(ray.ends.x - along, -half), min(ray.ends.y - along, half));
    var given = vec2<f32>(0.0);
    if lamp.aim.w < -1.5 {
        if part.x < part.y {
            given = fog_lamp_sum(part.x, part.y, near2, range);
        }
    } else {
        // A spot's cone has an edge no such sum has: within it, six places (Gauss and
        // Legendre's) by the angle the ray is seen under from the lamp, which has the square of
        // the distance in it.
        let ahead = dot(off, lamp.aim.xyz);
        let turn = dot(ray.way, lamp.aim.xyz);
        if lamp.aim.w > 0.0 {
            part = fog_in_cone(part, h2, ahead, turn, lamp.aim.w);
        }
        if part.x < part.y {
            var places = array<vec2<f32>, 3>(vec2<f32>(0.2386192, 0.4679139), vec2<f32>(0.6612094, 0.3607616), vec2<f32>(0.9324695, 0.1713245));
            let near = sqrt(near2);
            let first = atan(part.x / near);
            let last = atan(part.y / near);
            let reach = 0.5 * (last - first);
            for (var i = 0u; i < 6u; i++) {
                let place = places[i >> 1u];
                let s = near * tan(0.5 * (first + last) + select(-reach, reach, (i & 1u) == 1u) * place.x);
                let fade = max(1.0 - sqrt(near2 + s * s) / range, 0.0);
                let facing = (ahead + turn * s) / sqrt(h2 + s * s);
                let arrives = fade * fade * smoothstep(lamp.aim.w, lamp.color.w, facing) * place.y * reach / near;
                given += vec2<f32>(arrives, arrives * s);
            }
        }
    }
    if given.x <= 0.0 {
        return vec4<f32>(0.0);
    }
    let middle = along + clamp(given.y / given.x, part.x, part.y);
    // A tenth of the range squared makes it as much in all as surfaces are lit with.
    let sent = lamp.color.rgb * (fog_sends(ray, middle) * given.x * 0.1 * range * range * amount);
    return vec4<f32>(sent, fog_bright(sent) * middle);
}

// How bright a light looks.
fn fog_bright(light: vec3<f32>) -> f32 {
    return dot(light, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// `sum` as it comes through a physical sky's air, taken once for a pixel: where the light of
// all its lamps has its middle.
fn fog_through_air(sum: vec4<f32>, ray: FogRay) -> vec3<f32> {
    if view.atmosphere.x < 0.5 || sum.w <= 0.0 {
        return sum.rgb;
    }
    return sum.rgb * sky_transmission(ray.way * (sum.w / max(fog_bright(sum.rgb), 1e-20)));
}

// The masks (`fog_cells.rs`) of the column and the row of the picture that `world`, a place
// ahead of the eye, is in, and of its slice of depth; and one that has every lamp that lights
// the fog.
const FOG_ANYWHERE: vec3<u32> = vec3<u32>(65u);
fn fog_cell(world: vec3<f32>) -> vec3<u32> {
    let at = view.lamps.clip * vec4<f32>(world, 1.0);
    let cell = (at.xy / at.w * 0.5 + 0.5) * vec2<f32>(32.0, 18.0);
    let depth = dot(view.lamps.plane.xyz, world) + view.lamps.plane.w;
    let slice = (depth - view.lamps.fog_depths.x) * view.lamps.fog_depths.y;
    let place = clamp(vec3<f32>(cell, slice), vec3<f32>(0.0), vec3<f32>(31.0, 17.0, 15.0));
    return vec3<u32>(place) + vec3<u32>(0u, 32u, 50u);
}

// The strongest lamps in a mask, sixteen bits each.
fn fog_strongest(cell: u32) -> u32 {
    return view.lamps.fog_strongest[cell >> 3u][(cell >> 1u) & 3u] >> ((cell & 1u) * 16u);
}

// Which is the one bit set in `bit`, by a float's exponent: WebGL2 has no instruction for it.
fn fog_place(bit: u32) -> u32 {
    return (bitcast<u32>(f32(bit)) >> 23u) - 127u;
}

// The light the lamps in the masks of `cell` give the fog along `ray`: the strongest of them,
// then those past.
fn lamps_in_fog(ray: FogRay, cell: vec3<u32>) -> vec3<f32> {
    if view.atlas.z < 0.5 { return vec3<f32>(0.0); }
    var sum = vec4<f32>(0.0);
    var left = fog_strongest(cell.x) & fog_strongest(cell.y) & fog_strongest(cell.z) & 0xffffu;
    while left != 0u {
        let bit = left & (~left + 1u);
        left ^= bit;
        let at = fog_place(bit);
        sum += lamp_in_fog(view.lights[at], view.lamps.fog[at >> 2u][at & 3u], ray);
    }
    let more = view.lamps.fog_more[cell.x] & view.lamps.fog_more[cell.y] & view.lamps.fog_more[cell.z];
    for (var word = 0u; word < 4u; word++) {
        left = more[word];
        while left != 0u {
            let bit = left & (~left + 1u);
            left ^= bit;
            let at = word * 32u + fog_place(bit);
            sum += lamp_in_fog(view.lamps.lights[at], view.lamps.fog[(at >> 2u) + 4u][at & 3u], ray);
        }
    }
    return fog_through_air(sum, ray);
}

// `colour`, as the pass writes it (linear in HDR, else encoded), with `light` added.
fn with_fog_light(colour: vec3<f32>, light: vec3<f32>) -> vec3<f32> {
    if HDR { return colour + light; }
    if all(light <= vec3<f32>(0.0)) { return colour; }
    return encoded(min(linear(colour) + light, vec3<f32>(1.0)));
}
