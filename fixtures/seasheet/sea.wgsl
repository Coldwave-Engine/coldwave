// The sea's surface: its own paint, darkened and lightened by ripples and flecked with foam,
// both in its first picture (green and red), read twice and scrolled by the step clock, and
// all of it lit by its second picture, laid once over the whole sea through its second uvs
// (the shore's light).
//
// The numbers: p1 how deep the ripples shade (handed as p[0].y); p8 and p9 how fast the
// foam drifts across and down, in uvs a second, and p10 how much foam shows (`more()`).
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let m = more();
    let drift = vec2<f32>(m[0].x, m[0].y) * clock();
    // Every picture is read first, where the flow is the same for every pixel.
    let foam = textureSample(picture_0, picture_sampler, uv + drift).r;
    let ripples = textureSample(picture_0, picture_sampler, uv * 2.0 - drift.yx).g;
    let shore = textureSample(picture_1, picture_sampler, uv2).r;
    let water = color.rgb * mix(1.0 - p[0].y, 1.0 + p[0].y, ripples);
    let foamed = mix(water, vec3<f32>(0.85, 0.92, 1.0), foam * m[0].z);
    return vec4<f32>(foamed * shore, color.a);
}
