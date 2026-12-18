// A 3D game's specks (the `specks` feature): the fragment the specks' pipeline draws with,
// put after `main.wgsl` in the lit module (`stage::module`) only in a program with specks,
// so a player for a game with none carries none of it.

// A 3D game's speck (`Drawn::Specks`), unlit: its colour times its picture's, premultiplied
// as the pass blends. The colour's alpha is how much it covers what is behind it (0 adds its
// light, `Emitter.add`); all of it is faded by its opacity (`look.w`), by its picture's alpha
// and, with `own.x` above 0 (`Emitter.soft`), towards the rim of the circle in its square.
// In haze or the air, what it covers fades to the haze's colour and the light it adds to
// nothing, as a surface there does. The engine's plain square (`own.y` 1) reads no picture,
// so the run of any painted square may draw it (`frost_render`'s `specks::ride`); and with
// `own.w` above 0 (`Emitter.depth_fade`) it fades out over that many units before the
// surface behind it ([`met`]).
@fragment
fn speck_fragment(corner: Corner) -> @location(0) vec4<f32> {
    let sampled = textureSample(base_picture, paint_sampler, paint_uv(corner.uv));
    let picture = select(sampled, vec4<f32>(1.0), corner.own.y > 0.5);
    let soft = corner.own.x;
    // The square's own uv: a picture's cell (`own.z` 1) is reached by whole cells, which
    // `fract` takes off. Any other's uv is read as it is: a pixel at its rim may lie a little
    // past the square, where `fract` would wrap it to the far side.
    let own_uv = select(corner.uv, fract(corner.uv), corner.own.z > 0.5);
    let rim = clamp((1.0 - 2.0 * length(own_uv - vec2<f32>(0.5))) / max(soft, 0.0001), 0.0, 1.0);
    let edge = select(1.0, rim * rim * (3.0 - 2.0 * rim), soft > 0.0);
    let left = corner.look.w * picture.a * edge * met(corner);
    let cover = corner.color.a;
    let light = linear(corner.color.rgb) * linear(picture.rgb);
    added = true;
    let faded = aired(light, corner.world);
    added = false;
    let covered = aired(light, corner.world);
    return vec4<f32>(covered - (covered - faded) * (1.0 - cover), cover) * left;
}

// How much of a speck is left `own.w` units or less before the surface behind it at its
// pixel: none where it meets it, all of it that far before, straight between. How far
// ahead that surface is comes from the `distance` pass the graph draws for a game whose
// specks ask (`ahead_bits`); a pass that reads none reads all ones, and fades nothing.
fn met(corner: Corner) -> f32 {
    if corner.own.w <= 0.0 {
        return 1.0;
    }
    let bits = ahead_bits(vec2<i32>(corner.position.xy));
    if bits == 0xffffffffu {
        return 1.0;
    }
    return clamp((bitcast<f32>(bits) - ahead(corner.world)) / corner.own.w, 0.0, 1.0);
}
