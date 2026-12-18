// `add`: the first target read, with the second spread over it smoothly and added,
// `strength` times.
//
// Between 8-bit targets (WHOLE_LEVELS) it counts in levels, 0 to 255, in whole numbers, so
// every device writes the same bytes (`bloom.rs` is this on the CPU, and says why). No
// sampler weighs the second target: the written pixel's centre is worked out in 256ths of
// the second target's pixels (for one a quarter of the size, 1, 3, 5 or 7 eighths between
// two of them, exactly), the four whole pixels it lies between are weighed by those
// 256ths, and the strength is made whole by a power of two (from -64 to 64).
fn levels(colour: vec4<f32>) -> vec4<i32> {
    return vec4<i32>(clamp(colour, vec4<f32>(0.0), vec4<f32>(1.0)) * 255.0 + 0.5);
}

fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let base = one(under_one(at));
    if WHOLE_LEVELS {
        let under = levels(base);
        // The centre, in 256ths of the second target's pixels, less the half pixel to
        // its pixels' own centres: 256 * ((x + 0.5) * small / wide - 0.5), to the nearest.
        let small = two_size();
        let wide = vec2<i32>(size);
        let scaled = vec2<i32>(at) * small;
        let whole = scaled / wide;
        let p = whole * 256 + ((scaled - whole * wide) * 512 + small * 256 + wide) / (wide * 2) - 128;
        // Nothing shifted here is below 0, so a shift is the division, on every device.
        let low = ((p + 256) >> vec2<u32>(8u)) - 1;
        let f = p - low * 256;
        let above = levels(two(low)).rgb * (256 - f.x) + levels(two(low + vec2<i32>(1, 0))).rgb * f.x;
        let below = levels(two(low + vec2<i32>(0, 1))).rgb * (256 - f.x)
            + levels(two(low + vec2<i32>(1, 1))).rgb * f.x;
        // In 65536ths of a level (16,711,680 at most), then in 64ths, which is exact for
        // weights in eighths: 16,320 at most.
        let glow = (above * (256 - f.y) + below * f.y + vec3<i32>(512)) >> vec3<u32>(10u);
        // The strength in 65536ths. A level is then 64 * 65536, and 255 of them `most`:
        // the glow is cut to what reaches the brim before it is multiplied, so the product
        // is at most `most` + 64 * 65536 and the total under twice `most`, below 2^31.
        let times = i32(floor(clamp(strength, -64.0, 64.0) * 65536.0 + 0.5));
        let most = 255 * 64 * 65536;
        let cut = vec3<i32>(most / max(abs(times), 1) + 1);
        let added = min(min(glow, cut) * abs(times), vec3<i32>(most));
        let total = under.rgb * (64 * 65536) + select(added, -added, times < 0);
        let level = min((max(total, vec3<i32>(0)) + vec3<i32>(32 * 65536)) >> vec3<u32>(22u), vec3<i32>(255));
        return vec4<f32>(vec4<f32>(vec4<i32>(level, under.a)) / 255.0);
    }
    let glow = two_soft(at / size).rgb;
    // An 8-bit attachment clamps on write. A float attachment must keep radiance
    // above one for the passes after this one, especially tone mapping.
    return vec4<f32>(base.rgb + glow * strength, base.a);
}
