// What one light gives a toon surface: its colour in a dark band or a light one, with
// nothing between. The engine calls it for the sun, for each light near and for the moon.
//
// How far the surface faces the light and how much of the light gets past what casts
// shadows are one number here, so the shadow a thing casts ends as the band on a ball does.
// The cut is a smoothstep a few hundredths wide, not a step: a step puts a whole band on
// one side or the other of a rounding, which graphics cards do not share.
fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    // p0: how bright the dark band is, of the light one. p1: where the cut is, 0 to 1.
    let facing = max(dot(n, towards), 0.0) * reach;
    let band = smoothstep(p[0].y - 0.03, p[0].y + 0.03, facing);
    return base * radiance * mix(p[0].x, 1.0, band);
}
