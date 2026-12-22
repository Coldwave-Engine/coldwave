// The grade, in linear light before the curve: a little less colour in the greys, none
// taken from the lanterns; the picture's corners a little darker, as a lens leaves them.
// `Pass`: p0 how much colour the air keeps, p1..p3 a tint, p4 how dark the corners go.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let c = one(under_one(at));
    let p = numbers();
    let grey = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let warm = clamp((c.r - c.b) / max(c.r + c.b, 0.0001) * 2.2, 0.0, 1.0);
    let kept = mix(p[0].x, 1.0, warm);
    let tint = mix(p[0].yzw, vec3<f32>(1.0), warm);
    let off = (at / size - 0.5) * vec2<f32>(1.0, 0.72);
    let corner = 1.0 - p[1].x * smoothstep(0.22, 0.66, length(off));
    return vec4<f32>(mix(vec3<f32>(grey), c.rgb, kept) * tint * corner, c.a);
}
