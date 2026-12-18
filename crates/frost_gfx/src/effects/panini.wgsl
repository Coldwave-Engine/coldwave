// `panini`: the picture as the Panini projection of distance `strength` sees it (0 none, 1
// cylindrical): the middle as it was, the edges of a wide view pulled in, scaled to fill
// the frame. The written pixel is a point of the Panini image; where that point is in the
// plain perspective picture is read, smoothly.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let ndc = vec2<f32>(at.x / size.x * 2.0 - 1.0, 1.0 - at.y / size.y * 2.0);
    let seen = ndc * lens().xy * lens().z;
    let d = strength;
    let view_distance = 1.0 + d;
    let hypotenuse = seen.x * seen.x + view_distance * view_distance;
    let crossing = seen.x * d;
    let on_cylinder = (-crossing * seen.x + view_distance * sqrt(hypotenuse - crossing * crossing)) / hypotenuse + d;
    let plain = seen * (on_cylinder / view_distance) / (on_cylinder - d);
    let back = plain / lens().xy;
    return one_soft(vec2<f32>(back.x * 0.5 + 0.5, 0.5 - back.y * 0.5));
}
