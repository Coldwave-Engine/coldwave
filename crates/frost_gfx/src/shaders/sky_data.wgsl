// Owns explicit float-atlas lookup and octahedral mapping. Reads frame_floats and View.
// No hardware filtering, transcendental atmosphere formula, clock or history.
fn sky_uv(d: vec3<f32>) -> vec2<f32> {
    let sum = max(abs(d.x) + abs(d.y) + abs(d.z), 0.000001);
    var p = d.xz / sum;
    if d.y < 0.0 {
        p = (1.0 - abs(p.yx)) * select(vec2<f32>(1.0), vec2<f32>(-1.0), p < vec2<f32>(0.0));
    }
    return p * 0.5 + 0.5;
}
fn sky_sample4(rect: vec4<u32>, uv: vec2<f32>) -> vec4<f32> {
    let p = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)) * vec2<f32>(rect.zw - 1u);
    let a = vec2<u32>(floor(p));
    let f = floor((p - vec2<f32>(a)) * 256.0 + 0.5) / 256.0;
    let b = min(a + 1u, rect.zw - 1u);
    let c00 = textureLoad(frame_floats, vec2<i32>(rect.xy + a), 0);
    let c10 = textureLoad(frame_floats, vec2<i32>(rect.xy + vec2<u32>(b.x, a.y)), 0);
    let c01 = textureLoad(frame_floats, vec2<i32>(rect.xy + vec2<u32>(a.x, b.y)), 0);
    let c11 = textureLoad(frame_floats, vec2<i32>(rect.xy + b), 0);
    return (c00 * (1.0 - f.x) + c10 * f.x) * (1.0 - f.y) + (c01 * (1.0 - f.x) + c11 * f.x) * f.y;
}
fn sky_sample(rect: vec4<u32>, uv: vec2<f32>) -> vec3<f32> {
    return sky_sample4(rect,uv).rgb;
}
fn sky_view_uv(d:vec3<f32>)->vec2<f32> {
    let flat=length(d.xz);
    if flat<0.000001 {return sky_uv(d);}
    let y=sqrt(abs(d.y)*flat)*select(1.0,-1.0,d.y<0.0);
    return sky_uv(vec3<f32>(d.x,y,d.z));
}
// `spread` is the radians the fragment spans. A pictured sky is seen from its own finer square, under the atlas from row 192 where
// the atlas is taller than that (`SkyData::picture_rect`); its light is from the 64.
fn sky_radiance(dir: vec3<f32>, spread: f32) -> vec3<f32> {
    let tall = u32(view.atlas.y);
    var seen = vec4<u32>(0u, 0u, 64u, 64u);
    if tall > 192u {
        seen = vec4<u32>(0u, 192u, tall - 192u, tall - 192u);
    }
    let sky=sky_sample(seen,sky_view_uv(dir));
    let old=sky_sample(vec4<u32>(64u,0u,64u,64u),sky_view_uv(dir));
    let base=old*(1.0-view.atmosphere.w)+sky*view.atmosphere.w;
    if view.weather[0].w<0.5 {return base;}
    return weather_clouds(dir,base+weather_night(dir)+sky_celestial(dir),spread);
}
// The air's own light along `dir`: the tables and, with weather, the twilight's and the
// night's glow; no cloud, star or disc. What the air between the eye and a surface
// scatters towards it.
fn sky_air(dir: vec3<f32>) -> vec3<f32> {
    let tall = u32(view.atlas.y);
    var seen = vec4<u32>(0u, 0u, 64u, 64u);
    if tall > 192u {
        seen = vec4<u32>(0u, 192u, tall - 192u, tall - 192u);
    }
    let sky=sky_sample(seen,sky_view_uv(dir));
    let old=sky_sample(vec4<u32>(64u,0u,64u,64u),sky_view_uv(dir));
    let base=old*(1.0-view.atmosphere.w)+sky*view.atmosphere.w;
    if view.weather[0].w<0.5 {return base;}
    return base+weather_night(dir);
}
fn sky_reflection(dir: vec3<f32>, rough: f32) -> vec3<f32> {
    let level = clamp(rough, 0.0, 1.0) * 5.0;
    let low = u32(floor(level));
    let f = level - f32(low);
    let a = sky_sample(vec4<u32>(256u, low * 32u, 32u, 32u), sky_uv(dir));
    let b = sky_sample(vec4<u32>(256u, min(low + 1u, 5u) * 32u, 32u, 32u), sky_uv(dir));
    let old_a=sky_sample(vec4<u32>(128u,low*32u,32u,32u),sky_uv(dir));
    let old_b=sky_sample(vec4<u32>(128u,min(low+1u,5u)*32u,32u,32u),sky_uv(dir));
    return (old_a*(1.0-f)+old_b*f)*(1.0-view.atmosphere.w)+(a*(1.0-f)+b*f)*view.atmosphere.w;
}
fn cloud_shadow(at: vec3<f32>) -> f32 {
    if view.weather[0].w<0.5 {return 1.0;}
    let distance=view.weather[1].z/max(view.sky[6].y,0.08);
    return 1.0/(1.0+cloud_amount(at.xz+view.sky[6].xz*distance,0u)*1.6);
}
fn sky_transmission(off: vec3<f32>) -> vec3<f32> {
    let distance = max(length(off), 0.000001);
    return sky_sample(vec4<u32>(288u, 32u, 64u, 32u), vec2<f32>(max(distance - view.atmosphere.z, 0.0) / view.atmosphere.y, off.y / distance * 0.5 + 0.5));
}
