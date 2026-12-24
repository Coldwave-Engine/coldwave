// A 3D game's specks (the `specks` feature): the fragment the specks' pipeline draws with,
// put after `main.wgsl` in the lit module (`stage::module`) only in a program with specks,
// so a player for a game with none carries none of it.

// A 3D game's speck (`Drawn::Specks`): its colour times its picture's, premultiplied
// as the pass blends. The colour's alpha is how much it covers what is behind it (0 adds its
// light, `Emitter.add`); all of it is faded by its opacity (`look.w`), by its picture's alpha
// and, with `own.x` above 0 (`Emitter.soft`), towards the rim of the circle in its square.
// In haze or the air, what it covers fades to the haze's colour and the light it adds to
// nothing, as a surface there does. The engine's plain square (`own.y` 1) reads no picture,
// so the run of any painted square may draw it (`frost_render`'s `specks::ride`); and with
// `own.w` above 0 (`Emitter.depth_fade`) it fades out over that many units before the
// surface behind it ([`met`]). Its light is its colour's times `glow` (`emission.x`, 1 for
// one that sets none, [`shining`]), and with `look.x` 0 or above its picture is an effect sheet
// ([`effect`]). With `own.z` 2 more (`Emitter.face = "ground"`) it lies on the surface
// behind each of its pixels ([`lying`]), and with 4 or 5 there it is a decal ([`decal`]). A
// ribbon's corner (`emission.w` 1) says how much of
// it is left there, in its second uv's first number.
@fragment
fn speck_fragment(corner: Corner) -> @location(0) vec4<f32> {
    // Read in uniform control flow, as a sample that takes its level from its neighbours
    // must be; a lying square reads again where it lies, at the level of the square's own.
    let painted = paint_uv(corner.uv);
    var sampled = textureSample(base_picture, paint_sampler, painted);
    let across = vec4<f32>(dpdx(painted), dpdy(painted));
    let beside = dpdx(corner.world);
    let below = dpdy(corner.world);
    if corner.own.z > 3.5 {
        return decal(corner, beside, below);
    }
    let lies = corner.own.z > 1.5;
    var ground = vec3<f32>(0.0, 0.0, 1.0);
    if lies {
        ground = lying(corner);
        sampled = textureSampleGrad(base_picture, paint_sampler, paint_uv(corner.uv + ground.xy), across.xy, across.zw);
    }
    let uv = corner.uv + ground.xy;
    let plain = corner.own.y > 0.5;
    let picture = select(sampled, vec4<f32>(1.0), plain);
    let soft = corner.own.x;
    // The square's own uv: a picture's cell (`own.z` 1) is reached by whole cells, which
    // `fract` takes off. Any other's uv is read as it is: a pixel at its rim may lie a little
    // past the square, where `fract` would wrap it to the far side.
    let cells = corner.own.z - select(0.0, 2.0, lies) > 0.5;
    let own_uv = select(uv, fract(corner.uv) + ground.xy, cells);
    let rim = clamp((1.0 - 2.0 * length(own_uv - vec2<f32>(0.5))) / max(soft, 0.0001), 0.0, 1.0);
    let edge = select(1.0, rim * rim * (3.0 - 2.0 * rim), soft > 0.0);
    if lies {
        // Only where the surface under it lies within the square, and near its height.
        let inside = all(own_uv >= vec2<f32>(0.0)) && all(own_uv <= vec2<f32>(1.0));
        let kept = select(0.0, ground.z, inside) * edge;
        let sheet = select(sampled, made(own_uv), plain);
        // Hazed as far off as where it lies, not where its square is drawn (`NEARER`).
        var lain = corner;
        lain.world = view.eye.xyz + (corner.world - view.eye.xyz) / NEARER;
        if corner.look.x >= 0.0 {
            return effect(lain, sheet, kept);
        }
        let light = linear(corner.color.rgb) * linear(picture.rgb) * shining(lain);
        added = true;
        let faded = aired(light, lain.world);
        added = false;
        let dark = aired(vec3<f32>(0.0), lain.world);
        let cover = corner.color.a;
        return vec4<f32>(faded + dark * cover, cover) * corner.look.w * picture.a * kept;
    }
    if corner.look.x >= 0.0 {
        return effect(corner, select(sampled, made(own_uv), plain), edge * met(corner));
    }
    let here = select(1.0, corner.uv2.x, corner.emission.w > 0.5);
    let left = corner.look.w * picture.a * edge * met(corner) * here;
    let cover = corner.color.a;
    let light = linear(corner.color.rgb) * linear(picture.rgb) * shining(corner);
    added = true;
    let faded = aired(light, corner.world);
    added = false;
    let covered = aired(light, corner.world);
    return vec4<f32>(covered - (covered - faded) * (1.0 - cover), cover) * left;
}

// What a speck's colour is multiplied by: its own light, `glow` (`emission.x`), or as much of
// it as `emission.w` is below 0 (`Emitter.lit`) the light that reaches it, as rain or dust is
// seen. It has no side, so each light finds it as it finds a white surface that faces it: the
// sky's from all round, the sun's, the moon's and the strongest lamps'. Nothing's shadow
// falls on it.
fn shining(corner: Corner) -> vec3<f32> {
    let own = vec3<f32>(corner.emission.x);
    if corner.emission.w >= 0.0 {
        return own;
    }
    var reached = view.ambient.rgb;
    var day = view.sun_color.rgb;
    // Asked of the view: no speck's pipeline has a physical sky's twin.
    if view.atmosphere.x > 0.5 {
        reached += max(view.sh[0].rgb * 0.282095, vec3<f32>(0.0)) + view.moon_color.rgb;
        day *= cloud_shadow(corner.world);
    }
    reached += day;
    for (var i = 0u; i < u32(view.ambient.w); i++) {
        let lamp = view.lights[i];
        let towards = lamp.at.xyz - corner.world;
        let distance = length(towards);
        let fade = max(1.0 - distance / lamp.at.w, 0.0);
        if fade > 0.0 {
            var cone = 1.0;
            if lamp.aim.w > -1.5 {
                cone = smoothstep(lamp.aim.w, lamp.color.w, dot(-towards / max(distance, 0.0001), lamp.aim.xyz));
            }
            reached += lamp.color.rgb * fade * fade * cone;
        }
    }
    return mix(own, reached, -corner.emission.w);
}

// How far past the dissolve map an eroded part fades out: a soft edge, not a cut.
const ERODED: f32 = 0.16;

// A speck drawn from an effect sheet (`Emitter.core`, `shade`, `erode`), as the material of
// a high-end game's effects is: red its shape, green its hot core, blue the order it is
// eaten in, alpha its dark halo. Its light is its colour times the shape and, whitened, times
// the core and `core` (`emission.y`), all times what it shines with ([`shining`]); it covers what is
// behind it by its shape times how solid it is (`color.a`, 1 - `add`) and by its halo times
// `shade` (`emission.z`), so a pale shape reads on pale ground, and by its light where that
// is as bright as white; and every part of it whose
// dissolve map is below how far it is eroded (`look.x`) is eaten, over a soft edge. In haze
// its light fades to nothing and what it covers to the haze's colour, as a speck's does.
// `edge` is how much of it is left by its rim, the surface behind and where it lies.
fn effect(corner: Corner, sheet: vec4<f32>, edge: f32) -> vec4<f32> {
    let eaten = corner.look.x * (1.0 + ERODED) - ERODED;
    let cut = clamp((sheet.b - eaten) / ERODED, 0.0, 1.0);
    let tint = linear(corner.color.rgb);
    // The core is the colour run hotter, each channel held at white as film holds it: an
    // orange flame's core turns yellow, a blue one's cyan, and a dull red stays red.
    let hot = min(tint * 4.0, vec3<f32>(1.0)) * sheet.g * corner.emission.y;
    let light = (tint * sheet.r + hot) * cut * shining(corner);
    // What is as bright as white is as solid as it is bright: a hot ember or a flame's core
    // keeps its colour over pale ground instead of washing out with it, and marks itself
    // for `taa` (alpha is what it covers), which then takes its moving light from the new
    // frame rather than from what was there before, so a thin ember does not fade away.
    let bright = min(max(light.r, max(light.g, light.b)), 1.0);
    let made = (sheet.r * corner.color.a + sheet.a * corner.emission.z) * cut;
    let cover = clamp(max(made, bright * bright), 0.0, 1.0);
    added = true;
    let faded = aired(light, corner.world);
    added = false;
    let dark = aired(vec3<f32>(0.0), corner.world);
    return vec4<f32>(faded + dark * cover, cover) * corner.look.w * edge;
}

// The sheet the engine's plain square is, read as an effect sheet: round, white-hot at its
// middle, eaten from its rim in, with a halo a little wider than it.
fn made(uv: vec2<f32>) -> vec4<f32> {
    let middle = clamp(1.0 - 2.0 * length(uv - vec2<f32>(0.5)), 0.0, 1.0);
    let shape = middle * middle * (3.0 - 2.0 * middle);
    let hot = clamp(2.0 * middle - 1.0, 0.0, 1.0);
    return vec4<f32>(shape, hot * hot, middle, clamp(1.6 * middle, 0.0, 1.0));
}

// How near the eye a lying square is drawn, as a share of the way (`facing.rs`'s
// `NEARER`): the same pixels as where it lies, before every surface it may lie on.
const NEARER: f32 = 0.25;

// Where on a square lying on the ground (`Emitter.face = "ground"`) the surface behind this
// pixel is, as a move of its uv, and how much of it is kept there. The square is drawn
// `NEARER` of the way from the eye, over the pixels of where it lies, so its uv here is
// where this pixel's ray meets its own flat plane; the surface the ray meets (from the
// `distance` pass, how far ahead it is) may be above or below that plane, and its uv is
// moved by the difference across the ground, turned and scaled as the square is
// (`look.y` the cosine of its turn over its size, `own.w` the sine). So it lies on uneven
// ground, stairs and slopes. What is more than a quarter of its size above or below its
// plane is not it, and fades out. With no `distance` pass it lies on its plane.
fn lying(corner: Corner) -> vec3<f32> {
    let eye = view.eye.xyz;
    let ray = corner.world - eye;
    let plane = eye + ray / NEARER;
    var surface = plane;
    let bits = ahead_bits(vec2<i32>(corner.position.xy));
    if bits != 0xffffffffu {
        surface = eye + ray * (bitcast<f32>(bits) / max(ahead(corner.world), 1e-6));
    }
    let d = surface - plane;
    let turn = vec2<f32>(corner.look.y, corner.own.w);
    let moved = vec2<f32>(turn.x * d.x - turn.y * d.z, turn.y * d.x + turn.x * d.z);
    let height = abs(d.y) * length(turn) * 4.0;
    return vec3<f32>(moved, 1.0 - smoothstep(0.75, 1.0, height));
}

// A decal (`Decal`, `frost_render`'s `decals.rs`): a mark on every surface inside its box.
// Its square is drawn before all its box may hold, turned to the eye, so each pixel's ray
// meets a surface behind it (the `distance` pass; none, and nothing is drawn). Where that
// surface is from the box's middle (`emission.yzw`), along the box (`look.xy`, its turn over
// its width) and across (`look.z`, one over its height), is where in the mark it is: outside
// the box, or more than its reach above or below the middle, nothing. Its picture is laid
// as many times along it as the whole fours of its uv say, moved by `own.w`, and read at
// the level of a level floor there seen through this pixel (`beside` and `below`: how the
// square's place changes to the next pixel), so a far mark does not shimmer and one seen
// low is not blurred more than the floor it lies on. With `own.z` 5 its picture is an
// effect sheet, its shape and its hot core. It fades to its box's edges by `own.x` and
// toward the reach, and into haze as far off as the surface.
fn decal(corner: Corner, beside: vec3<f32>, below: vec3<f32>) -> vec4<f32> {
    let bits = ahead_bits(vec2<i32>(corner.position.xy));
    if bits == 0xffffffffu {
        return vec4<f32>(0.0);
    }
    let eye = view.eye.xyz;
    let ray = corner.world - eye;
    let far = bitcast<f32>(bits) / max(ahead(corner.world), 1e-6);
    let surface = eye + ray * far;
    // The whole fours: its sheet's cell, then how often it is laid and its reach in 16ths.
    let whole = round(corner.uv / 4.0 - vec2<f32>(0.125));
    let more = floor(whole / 64.0);
    let cell = whole - more * 64.0;
    let d = surface - vec3<f32>(corner.emission.yz, corner.emission.w);
    let p = boxed(d, corner.look);
    let rise = abs(d.y) * 16.0 / more.y;
    if any(abs(p) > vec2<f32>(0.5)) || rise > 1.0 {
        return vec4<f32>(0.0);
    }
    let soft = corner.own.x;
    let rim = clamp((1.0 - 2.0 * max(abs(p.x), abs(p.y))) / max(soft, 0.0001), 0.0, 1.0);
    let edge = select(1.0, rim * rim * (3.0 - 2.0 * rim), soft > 0.0) * (1.0 - smoothstep(0.75, 1.0, rise));
    let laid = vec2<f32>((p.x + 0.5) * more.x + corner.own.w, p.y + 0.5);
    let own_uv = vec2<f32>(fract(laid.x), laid.y);
    // A level floor at the surface's height, through the pixels beside and below.
    let steep = select(-1.0, 1.0, ray.y >= 0.0) * max(abs(ray.y), 0.05 * length(ray));
    let sx = (beside - ray * (beside.y / steep)) * far;
    let sy = (below - ray * (below.y / steep)) * far;
    let often = vec2<f32>(more.x, 1.0);
    let none = paint_uv(vec2<f32>(0.0));
    let ux = paint_uv(boxed(sx, corner.look) * often) - none;
    let uy = paint_uv(boxed(sy, corner.look) * often) - none;
    let sampled = textureSampleGrad(base_picture, paint_sampler, paint_uv(cell + own_uv), ux, uy);
    let plain = corner.own.y > 0.5;
    var there = corner;
    there.world = surface;
    if corner.own.z > 4.5 {
        there.look = vec4<f32>(0.0, 0.0, 0.0, corner.look.w);
        there.emission = vec4<f32>(corner.emission.x, 1.0, 0.0, 0.0);
        return effect(there, select(sampled, made(own_uv), plain), edge);
    }
    let picture = select(sampled, vec4<f32>(1.0), plain);
    let light = linear(corner.color.rgb) * linear(picture.rgb) * corner.emission.x;
    added = true;
    let faded = aired(light, surface);
    added = false;
    let dark = aired(vec3<f32>(0.0), surface);
    let cover = corner.color.a;
    return vec4<f32>(faded + dark * cover, cover) * corner.look.w * picture.a * edge;
}

// A way across the level, `v`, as a decal's box has it: along the box and across it, each
// 1 from edge to edge (`look.xy` its turn over its width, `look.z` one over its height).
fn boxed(v: vec3<f32>, look: vec4<f32>) -> vec2<f32> {
    let along = v.x * look.x - v.z * look.y;
    return vec2<f32>(along, (v.x * look.y + v.z * look.x) * look.z / length(look.xy));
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
