// Owns fog; reads shared View/paint as needed. No clock or history.
// `colour` at `world`, faded into the sky's horizon (view.sky[4], decoded in HDR) from the
// haze's start to its end, smoothly: sums and products only, the same on every backend.
// Light that is added to what is behind it (`added`, set by `mesh_fragment` and
// `speck_fragment`) fades to nothing.
fn hazed(colour: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    if view.haze.z < 0.5 {
        return colour;
    }
    let horizon = select(select(view.sky[4].rgb, linear(view.sky[4].rgb), HDR), vec3<f32>(0.0), added);
    let far = length(world - view.eye.xyz);
    if view.haze.z > 1.5 {
        let distance = far * view.haze.x;
        return mix(colour, horizon, 1.0 - exp(-distance * distance));
    }
    let t = clamp((far - view.haze.x) / max(view.haze.y - view.haze.x, 0.0001), 0.0, 1.0);
    return mix(colour, horizon, t * t * (3.0 - 2.0 * t));
}


// Physical aerial perspective is composed in linear light before presentation: what the
// air between the eye and the surface scatters, which no cloud or star behind it is part of.
fn sky_fog(colour: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    // A view model's draws are in no air (`View3::held_uniform`).
    if view.clock.y > 0.5 {
        return colour;
    }
    let off = world - view.eye.xyz;
    let transmission = sky_transmission(off);
    if added { return colour * transmission; }
    // Under clouds the air is lit less: by the clouds' mean shade round the eye.
    let shade = select(1.0, view.weather[4].w, view.weather[0].w > 0.5);
    return colour * transmission + sky_air(normalize(off)) * shade * (1.0 - transmission);
}
