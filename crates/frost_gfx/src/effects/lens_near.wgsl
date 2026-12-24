// The lens (`focused.rs`), third of seven, and the fourth again from the third's target:
// how far, at most, what is before the focus spreads within the pixels under each of this one.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let each = vec2<f32>(one_size()) / size;
    let first = vec2<i32>(floor((at - 0.5) * each));
    let end = min(vec2<i32>(ceil((at + 0.5) * each)), one_size());
    var most = 0.0;
    for (var y = first.y; y < end.y; y++) {
        for (var x = first.x; x < end.x; x++) {
            most = max(most, -one(vec2<i32>(x, y)).a);
        }
    }
    return vec4<f32>(-most);
}
