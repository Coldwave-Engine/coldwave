// An outline a texel wide round the sprite, in the colour `p0`, `p1`, `p2`, on the clear
// texels beside its shape; it blinks twice a second by the step's clock.
fn fragment(uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let beside = max(max(texel(-1, 0).a, texel(1, 0).a), max(texel(0, -1).a, texel(0, 1).a));
    let lit = fract(clock() * 2.0) < 0.5;
    if color.a < 0.5 && beside > 0.5 && lit {
        return vec4<f32>(p[0].xyz, 1.0);
    }
    return color;
}
