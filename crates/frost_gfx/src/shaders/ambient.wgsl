// Owns ambient; reads shared View/paint as needed. No clock or history.
// The sky's colour, in linear light, the way `dir` (one long) looks: as `sky.wgsl` draws it,
// with no sun.
fn sky_seen(dir: vec3<f32>) -> vec3<f32> {
    let low = 1.0 - clamp(dir.y, 0.0, 1.0);
    let above = mix(view.sky[4].rgb, view.sky[3].rgb, 1.0 - low * low * low);
    let under = mix(view.sky[4].rgb, view.sky[5].rgb, clamp(-dir.y * 12.0, 0.0, 1.0));
    return linear(select(above, under, dir.y < 0.0));
}


// Real L2 SH, already cosine-convolved on the CPU. Twin: SkyData::ambient.
fn sky_ambient(n: vec3<f32>) -> vec3<f32> {
    let x=n.x; let y=n.y; let z=n.z;
    let basis=array<f32,9>(0.282095,0.488603*y,0.488603*z,0.488603*x,
        1.092548*x*y,1.092548*y*z,0.315392*(3.0*z*z-1.0),1.092548*x*z,0.546274*(x*x-y*y));
    var light=vec3<f32>(0.0);
    for (var i=0u; i<9u; i++) { light += view.sh[i].rgb * basis[i]; }
    return max(light,vec3<f32>(0.0));
}
// Schlick environment fit with roughness attenuation. Products only; CPU twin env_brdf.
fn env_brdf(base: vec3<f32>, metal: f32, rough: f32, facing: f32) -> vec3<f32> {
    let f0 = vec3<f32>(0.04) * (1.0-metal) + base * metal;
    let v = 1.0-clamp(facing,0.0,1.0);
    let grazing = v*v*v*v*v*(1.0-rough)*(1.0-rough);
    return f0*(1.0-0.28*rough)+(1.0-f0)*grazing;
}
