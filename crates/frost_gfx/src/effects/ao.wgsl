// `ao`: ambient occlusion. Reads a `distance` pass's target (how far ahead of the eye each
// pixel's surface is, the four bytes of the number) and gives how open its surfaces are to
// the light that is everywhere: 1 in the open, less in a corner, a crease or under a thing,
// within `threshold` metres, darkened `strength` times, in sixteen bits (red the high
// byte, green the low). The lit meshes shade only that
// light and the sky by it, never a lamp's or the sun's.
//
// It writes a target half the distance's size each way: written pixel `h` is worked out
// for the distance's pixel `2h`, whole, with that target's own size and pixels, so it is
// the full picture's answer at one pixel of every four (the lit pass brings it back to its
// own pixels by how far ahead they are, `open` in `occlusion.wgsl`).
//
// Twelve looks around the pixel, on a fixed spiral turned by one of sixteen fixed turns
// (the written pixel's place in a 4 by 4 square): no clock and no random source, so the
// same picture every time. A look counts by how far it rises over the pixel's own surface,
// whose normal is worked out from the distances beside it, never from a derivative, and
// fades to nothing at `threshold`: sums, products, a division and a square root.

// The spiral: look `i` is the square root of (i + 0.5) / 12 out, the golden angle on from
// the one before, to the nearest 1/1024 (`occlusion::look` in the graphics crate).
const AO_KERNEL = array<vec2<f32>, 12>(
    vec2<f32>(0.2041015625, 0.0),
    vec2<f32>(-0.2607421875, 0.2392578125),
    vec2<f32>(0.0400390625, -0.455078125),
    vec2<f32>(0.328125, 0.4287109375),
    vec2<f32>(-0.6025390625, -0.1064453125),
    vec2<f32>(0.5712890625, -0.36328125),
    vec2<f32>(-0.19140625, 0.7109375),
    vec2<f32>(-0.3642578125, -0.701171875),
    vec2<f32>(0.791015625, 0.2890625),
    vec2<f32>(-0.822265625, 0.33984375),
    vec2<f32>(0.396484375, -0.84765625),
    vec2<f32>(0.29296875, 0.93359375),
);

// The turns, as a cosine and a sine: sixteenths of a whole turn in the order of a 4 by 4
// ordered dither, a tenth of a radian on, to the nearest 1/1024 (`occlusion::turn` in the graphics crate).
const AO_TURNS = array<vec2<f32>, 16>(
    vec2<f32>(0.9951171875, 0.099609375),
    vec2<f32>(-0.9951171875, -0.099609375),
    vec2<f32>(0.6328125, 0.7744140625),
    vec2<f32>(-0.6328125, -0.7744140625),
    vec2<f32>(0.099609375, -0.9951171875),
    vec2<f32>(-0.099609375, 0.9951171875),
    vec2<f32>(0.7744140625, -0.6328125),
    vec2<f32>(-0.7744140625, 0.6328125),
    vec2<f32>(0.2880859375, 0.95703125),
    vec2<f32>(-0.2880859375, -0.95703125),
    vec2<f32>(0.880859375, 0.47265625),
    vec2<f32>(-0.880859375, -0.47265625),
    vec2<f32>(0.95703125, -0.2880859375),
    vec2<f32>(-0.95703125, 0.2880859375),
    vec2<f32>(0.47265625, -0.880859375),
    vec2<f32>(-0.47265625, 0.880859375),
);

// How far ahead of the eye the surface at pixel `px` is, in metres: the float whose four
// bytes the pixel holds, so no bit of it is lost. Where nothing was drawn it is 2 to the 30.
fn ao_ahead(px: vec2<i32>) -> f32 {
    let b = vec4<u32>(one(px) * 255.0 + 0.5);
    return bitcast<f32>(b.x | (b.y << 8u) | (b.z << 16u) | (b.w << 24u));
}

// Where that surface is as the eye sees it: right, up and ahead of it, in metres. `per` is
// how far apart two pixels are at one metre ahead.
fn ao_place(px: vec2<i32>, ahead: f32, size: vec2<f32>, per: f32) -> vec3<f32> {
    let from_middle = vec2<f32>(px) + 0.5 - size * 0.5;
    return vec3<f32>(from_middle.x * per * ahead, -from_middle.y * per * ahead, ahead);
}

fn effect(at: vec2<f32>, half: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    // The distance's own size and pixel: everything below is in its pixels.
    let size = vec2<f32>(one_size());
    let px = min(vec2<i32>(at) * 2, one_size() - 1);
    let ahead = ao_ahead(px);
    let reach_m = max(threshold, 0.0001);
    // Half the frame's height at one metre ahead is the lens's `w`, whichever way it looks.
    let per = 2.0 * lens().w / size.y;
    // How many pixels the reach spans here: at most 0.15 of the frame's height, so a
    // surface right at the eye is looked round no further than that.
    let reach = min(reach_m / (per * ahead), size.y * 0.15);
    // Nothing drawn, or a reach under a pixel: open.
    if ahead > 500000000.0 || reach < 1.0 {
        return vec4<f32>(1.0);
    }
    let p = ao_place(px, ahead, size, per);
    // The normal from the nearer in distance of the two pixels beside it each way, so an
    // edge takes its own surface's; the pixel at the picture's edge has one beside it.
    let last = vec2<i32>(size) - 1;
    let left = ao_ahead(px - vec2<i32>(1, 0));
    let right = ao_ahead(px + vec2<i32>(1, 0));
    let above = ao_ahead(px - vec2<i32>(0, 1));
    let below = ao_ahead(px + vec2<i32>(0, 1));
    let by_left = px.x > 0 && (abs(left - ahead) < abs(right - ahead) || px.x >= last.x);
    let by_above = px.y > 0 && (abs(above - ahead) < abs(below - ahead) || px.y >= last.y);
    let along = select(
        ao_place(px + vec2<i32>(1, 0), right, size, per) - p,
        p - ao_place(px - vec2<i32>(1, 0), left, size, per),
        by_left,
    );
    let down = select(
        ao_place(px + vec2<i32>(0, 1), below, size, per) - p,
        p - ao_place(px - vec2<i32>(0, 1), above, size, per),
        by_above,
    );
    let facing = cross(along, down);
    let n = facing / max(sqrt(dot(facing, facing)), 0.000000000001);
    var turns = AO_TURNS;
    var kernel = AO_KERNEL;
    let h = vec2<i32>(at);
    let turn = turns[(h.x & 3) + (h.y & 3) * 4];
    var closed = 0.0;
    for (var i = 0; i < 12; i++) {
        let k = kernel[i];
        // On every backend the same pixel: the turned look is exact (its numbers are on a
        // grid of 1/1024, so no product or sum of them is rounded, fused or not), and the
        // reach it is taken out to is a whole number of pixels.
        let off = vec2<f32>(k.x * turn.x - k.y * turn.y, k.x * turn.y + k.y * turn.x) * floor(reach);
        let q = px + vec2<i32>(floor(off + 0.5));
        // A look outside the picture sees nothing in the way.
        if q.x < 0 || q.y < 0 || q.x > last.x || q.y > last.y {
            continue;
        }
        let v = ao_place(q, ao_ahead(q), size, per) - p;
        let far = dot(v, v);
        let fade = max(1.0 - far / (reach_m * reach_m), 0.0);
        // How steeply it rises over the surface, less a tenth: a surface that curves
        // gently, or is flat to the last bit of its distances, hides nothing of itself.
        let rise = max(dot(v, n) / sqrt(far + 0.00000001) - 0.1, 0.0);
        closed += rise * fade;
    }
    // How open the pixel is, from what its looks found closed: 1 with nothing, a trace
    // eased away (a backend's last bit of difference there is no shade), then falling fast
    // and never under 0.15 however much is round it, so a crease, a contact and the inside
    // of an arch read plainly and a gap a hand wide is deep shade, not black. Sums,
    // products and two divisions.
    let faint = closed * min(reach - 1.0, 1.0);
    let closed_by = faint * faint / (faint + 0.1);
    let open = (1.0 + 0.525 * closed_by) / (1.0 + 3.5 * closed_by);
    let shade = 1.0 - (1.0 - open) * clamp(strength, 0.0, 1.0);
    // Written to sixteen bits, the high byte in red and the low in green, for `ao_blur` to
    // soften: rounded to eight here, a value a backend works out a hair apart would be a
    // whole level apart there as often as the shade is steep.
    let level = u32(clamp(shade, 0.0, 1.0) * 65535.0 + 0.5);
    return vec4<f32>(f32(level >> 8u) / 255.0, f32(level & 255u) / 255.0, 0.0, 1.0);
}
