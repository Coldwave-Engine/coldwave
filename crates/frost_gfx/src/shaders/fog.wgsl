// Owns fog; reads shared View/paint as needed. No clock or history.
// `colour` at `world`, faded into the sky's horizon (view.sky[4], decoded in HDR) from the
// haze's start to its end, smoothly: sums and products only, the same on every backend;
// then into it again by the Sky's ground fog (`ground_fog`), where there is one.
// Light that is added to what is behind it (`added`, set by `mesh_fragment` and
// `speck_fragment`) fades to nothing.
fn hazed(colour: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    if view.haze.z < 0.5 && view.sky[4].w <= 0.0 {
        return colour;
    }
    let horizon = select(select(view.sky[4].rgb, linear(view.sky[4].rgb), HDR), vec3<f32>(0.0), added);
    let far = length(world - view.eye.xyz);
    if view.haze.z > 1.5 {
        let distance = far * view.haze.x;
        return mix(colour, horizon, 1.0 - exp(-distance * distance));
    }
    var hazy = colour;
    if view.haze.z > 0.5 {
        let t = clamp((far - view.haze.x) / max(view.haze.y - view.haze.x, 0.0001), 0.0, 1.0);
        hazy = mix(colour, horizon, t * t * (3.0 - 2.0 * t));
    }
    // Mixed only where fog is met, so a sky without it draws its old bits.
    let through = ground_fog(world - view.eye.xyz);
    if through < 1.0 {
        hazy = mix(horizon, hazy, through);
    }
    return hazy;
}

// How much of the light from `off` away comes through the Sky's ground fog (`Sky.fog`,
// `fog_height`, in `view.sky[3..5].w`): `thick` at y = 0, thinning by e each `height` up, met
// only past `start` (the haze's start). Exactly 1 with none, so a sky without fog draws as it
// did. The integral along the ray in closed form: exp and products only. Twin: lit/fog.rs.
fn ground_fog(off: vec3<f32>) -> f32 {
    let thick = view.sky[4].w;
    let start = view.sky[3].w;
    let far = length(off);
    if thick <= 0.0 || far <= start {
        return 1.0;
    }
    let height = max(view.sky[5].w, 0.01);
    let up = off.y / far;
    let span = far - start;
    let k = up / height;
    // The density where the fog is met and where the ray ends, each its own exponential:
    // one held to e^80 then multiplied by the other would lose the fog seen from high up.
    let first = thick * exp(min(-(view.eye.y + up * start) / height, 80.0));
    let last = thick * exp(min(-(view.eye.y + up * far) / height, 80.0));
    var depth = first * span;
    if abs(k * span) > 0.0001 {
        depth = (first - last) / k;
    }
    return exp(-min(depth, 80.0));
}


// Physical aerial perspective is composed in linear light before presentation: what the
// air between the eye and the surface scatters, which no cloud or star behind it is part of.
fn sky_fog(colour: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    // A view model's draws are in no air (`View3::held_uniform`).
    if view.clock.y > 0.5 {
        return colour;
    }
    let off = world - view.eye.xyz;
    let transmission = sky_transmission(off) * ground_fog(off);
    if added { return colour * transmission; }
    // Under clouds the air is lit less: by the clouds' mean shade round the eye.
    let shade = select(1.0, view.weather[4].w, view.weather[0].w > 0.5);
    return colour * transmission + sky_air(normalize(off)) * shade * (1.0 - transmission);
}
