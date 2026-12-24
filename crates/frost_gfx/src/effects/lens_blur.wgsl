// The lens (`focused.rs`), sixth of seven: the discs a lens makes of what is out of focus. Reads
// the half picture with its spreads (`lens_half`), how far what is before the focus reaches here
// (`lens_wide`), and the quarter picture (`lens_quarter`). Gives the blurred picture, and in
// alpha how much of it is before the focus and so covers what is sharp.
//
// Each pixel looks round itself and takes from a pixel there what that one spreads as far as
// here. So nothing in focus is ever spread, and what is behind spreads no farther than the
// pixel it lands on does, or a far lamp would shine round what stands nearer.
const LENS_TURN: f32 = 2.3999632;
// Discs wider than this each way are made from the quarter picture: as many looks fill them.
const LENS_WIDE: f32 = 6.0;

fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let px = vec2<i32>(at);
    let here = one(px);
    var reach = max(abs(here.a), abs(two_soft(at / size).a));
    if reach < 0.5 {
        // In focus: next to what is not, that is what is given, for the edge to be mixed with.
        for (var i = 0; i < 9; i++) {
            reach = max(reach, one(px + vec2<i32>(i % 3, i / 3) - 1).a);
        }
        if reach < 0.5 {
            return vec4<f32>(here.rgb, 0.0);
        }
        reach = max(reach, 2.0);
    }
    let coarse = reach > LENS_WIDE;
    let scale = select(1.0, 0.5, coarse);
    reach *= scale;
    let own = here.a * scale;
    // Behind the focus, and before it: the light, and how much of it.
    var far = vec4<f32>(0.0);
    var near = vec4<f32>(0.0);
    if here.a > 0.5 {
        far = vec4<f32>(here.rgb, 1.0);
    }
    let taps = clamp(i32(reach * reach * 1.5), 12, 64);
    let last = vec2<i32>(textureDimensions(third_read)) - 1;
    for (var i = 0; i < taps; i++) {
        let out = sqrt((f32(i) + 0.5) / f32(taps)) * reach;
        let turn = f32(i) * LENS_TURN;
        let there = vec2<i32>(floor(at * scale + vec2<f32>(cos(turn), sin(turn)) * out));
        var tap: vec4<f32>;
        if coarse {
            tap = textureLoad(third_read, clamp(there, vec2<i32>(0), last), 0);
        } else {
            tap = one(there);
        }
        let spread = tap.a * scale;
        if tap.a < -0.5 {
            // Its light is spread over its whole disc.
            let share = clamp(0.5 - spread - out, 0.0, 1.0) * reach * reach / (spread * spread * f32(taps));
            near += vec4<f32>(tap.rgb, 1.0) * share;
        } else if here.a < -0.5 {
            far += vec4<f32>(tap.rgb, 1.0);
        } else if tap.a > 0.5 {
            let held = select(spread, min(spread, own), here.a > 0.5);
            far += vec4<f32>(tap.rgb, 1.0) * clamp(held - out + 1.0, 0.0, 1.0);
        }
    }
    let covers = min(near.a, 1.0);
    let behind = select(here.rgb, far.rgb / max(far.a, 0.0001), far.a > 0.0);
    return vec4<f32>(mix(behind, near.rgb / max(near.a, 0.0001), covers), covers);
}
