// The lens (`focused.rs`), fifth of seven: the most of `lens_near` in two pixels each way, as far
// as anything spreads: what is before the focus is looked for where its own pixels are not.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    var most = 0.0;
    for (var i = 0; i < 25; i++) {
        most = max(most, -one(vec2<i32>(at) + vec2<i32>(i % 5, i / 5) - 2).a);
    }
    return vec4<f32>(most);
}
