// The grade, in linear light before the curve: how much light the lens takes (it opens in
// the dark hall and closes as the sea comes), a little less colour in the greys, a cool
// lift in the darks, and the picture's corners a little darker.
// `Pass`: p0 the light taken, p1 how much colour is kept, p2 how dark the corners go,
// p3..p5 what tint the darks have.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let p = numbers();
    let c = one(under_one(at));
    var light = max(c.rgb, vec3<f32>(0.0)) * p[0].x;
    let grey = dot(light, vec3<f32>(0.2126, 0.7152, 0.0722));
    light = mix(vec3<f32>(grey), light, p[0].y);
    let tint = vec3<f32>(p[0].w, p[1].x, p[1].y);
    light *= mix(tint, vec3<f32>(1.0), smoothstep(0.0, 0.35, grey));
    let off = (at / size - 0.5) * vec2<f32>(1.0, 0.72);
    let corner = 1.0 - p[0].z * smoothstep(0.22, 0.66, length(off));
    return vec4<f32>(light * corner, c.a);
}
