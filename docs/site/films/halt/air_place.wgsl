// The air is drawn on one square that fills the lens: its corners are put where the eye's
// view ends, a hand before the lens, wherever the thing itself stands.
fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let ahead = p[1].xyz;
    let right = normalize(cross(ahead, vec3<f32>(0.0, 1.0, 0.0)));
    let over = cross(right, ahead);
    let at = corner_uv * 2.0 - 1.0;
    let half_ = 0.35 * p[0].w * 1.08;
    return p[0].xyz + ahead * 0.35 + right * (at.x * half_ * 1.7778) - over * (at.y * half_);
}
