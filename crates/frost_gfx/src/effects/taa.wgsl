// `taa`: temporal anti-aliasing (`steady.rs` in the graphics crate says the whole of it).
// Reads the frame's colour; each surface's motion, which the `distance` pass it names
// writes beside how far ahead each pixel's surface is (`two`, `shaders/motion.wgsl`); and
// what it wrote the frame before with each pixel's distance in alpha, kept by `taa_keep`
// (`three`). The frame's alpha is what no see-through thing covers (`Mode::marks`). Gives the colour mixed with what was there before, found where the pixel's
// surface was and held to the colours round the pixel; at `strength` 1 a thirty-second of the new frame where it stands, up to 0.15 where it
// moves, at 0 the new frame alone.
//
// What the runner gives it each frame (`Pass.steady`): whether the lens has perspective (x)
// and how many frames were kept before this one (y: 0, none, as in the first frame, after
// a resize or a cut). `Pass.reproject` takes a pixel's place now and its distance to clip
// space the frame before (`steady::reprojection`): where a pixel with no surface (the sky)
// was.

// A colour tamed by its brightest part, so one very bright pixel weighs no more than a
// pixel of 1 in a mix (Karis), and back.
fn taa_tame(c: vec3<f32>) -> vec3<f32> {
    return c / (1.0 + max(c.r, max(c.g, c.b)));
}

fn taa_untame(c: vec3<f32>) -> vec3<f32> {
    return c / max(1.0 - max(c.r, max(c.g, c.b)), 0.0001);
}

// Luma and two colour differences, where the colours round a pixel cluster tightly.
fn taa_ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.25 * c.r + 0.5 * c.g + 0.25 * c.b, 0.5 * c.r - 0.5 * c.b, -0.25 * c.r + 0.5 * c.g - 0.25 * c.b);
}

fn taa_rgb(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z);
}

// What was kept at `uv`, read through a Catmull-Rom curve in five reads between pixels
// (so it is not softened a little more each frame), never below 0.
fn taa_kept(uv: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(third_read));
    let at = uv * size;
    let middle = floor(at - 0.5) + 0.5;
    let f = at - middle;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let t12 = (middle + w2 / w12) / size;
    let t0 = (middle - 1.0) / size;
    let t3 = (middle + 2.0) / size;
    var sum = three_soft(vec2<f32>(t12.x, t0.y)).rgb * (w12.x * w0.y);
    sum += three_soft(vec2<f32>(t0.x, t12.y)).rgb * (w0.x * w12.y);
    sum += three_soft(t12).rgb * (w12.x * w12.y);
    sum += three_soft(vec2<f32>(t3.x, t12.y)).rgb * (w3.x * w12.y);
    sum += three_soft(vec2<f32>(t12.x, t3.y)).rgb * (w12.x * w3.y);
    let weight = w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y;
    return max(sum / weight, vec3<f32>(0.0));
}

// What was kept in the three by three pixels round `uv`: whether the surface `ahead` metres
// ahead is the one kept there (`same`), and how far apart their colours are, tamed, in luma
// and colour differences (`spread`, the most less the least of each).
//
// The surface is the one kept when its distance lies between the nearest and the farthest
// kept there (a quarter either way). A range, not a match: far detail a pixel across, a
// window here and a wall a street behind there, is one or the other frame to frame; what
// arrived in front, or was hidden behind a thing that moved, is outside it; and where a
// see-through thing covered any of them (`taa_keep`'s -1) it is not a surface's. A lens
// without perspective is not tested (`flat`).
struct TaaAround {
    same: bool,
    spread: vec3<f32>,
}

fn taa_around(uv: vec2<f32>, ahead: f32, flat: bool) -> TaaAround {
    let size = vec2<i32>(textureDimensions(third_read));
    let middle = vec2<i32>(uv * vec2<f32>(size));
    var nearest = 1e30;
    var farthest = 0.0;
    var least = vec3<f32>(1e30);
    var most = vec3<f32>(-1e30);
    for (var i = 0; i < 9; i++) {
        let q = clamp(middle + vec2<i32>(i % 3 - 1, i / 3 - 1), vec2<i32>(0), size - 1);
        let kept = textureLoad(third_read, q, 0);
        nearest = min(nearest, kept.a);
        farthest = max(farthest, kept.a);
        let c = taa_ycocg(taa_tame(max(kept.rgb, vec3<f32>(0.0))));
        least = min(least, c);
        most = max(most, c);
    }
    // Kept where see-through things covered it (`taa_keep`'s -1): not a surface's.
    let same = flat || (nearest >= 0.0 && ahead >= 0.75 * nearest && ahead <= 1.33 * farthest + 0.01);
    return TaaAround(same, most - least);
}

fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let px = vec2<i32>(at);
    // The frame's colour, and how much of the pixel see-through things cover: the meshes
    // pass leaves in alpha what none covers (`Mode::marks`). What `taa` gives is whole.
    let drawn = one(px);
    let now = vec4<f32>(drawn.rgb, 1.0);
    let covered = 1.0 - clamp(drawn.a, 0.0, 1.0);
    let steady = written.steady;
    if steady.y < 0.5 || strength <= 0.0 {
        return now;
    }
    // The colours round the pixel: their mean, spread, least and most.
    var sum = vec3<f32>(0.0);
    var squares = vec3<f32>(0.0);
    var least = vec3<f32>(1e30);
    var most = vec3<f32>(-1e30);
    for (var i = 0; i < 9; i++) {
        let c = taa_ycocg(taa_tame(one(px + vec2<i32>(i % 3 - 1, i / 3 - 1)).rgb));
        sum += c;
        squares += c * c;
        least = min(least, c);
        most = max(most, c);
    }
    let mean = sum / 9.0;
    let spread = sqrt(max(squares / 9.0 - mean * mean, vec3<f32>(0.0)));
    let low = max(least, mean - 0.75 * spread);
    let high = min(most, mean + 0.75 * spread);
    // Where the pixel's surface was, from its own place, unmoved (what is kept is the picture
    // as at the pixels' middles): less its motion, with how far ahead it was then; or with
    // no surface, the sky, found by the cameras a million metres ahead, as good as
    // infinitely far (`w` there is that distance then).
    // Read under the pixel: the distance pass may draw another size than the meshes.
    let motion = two(under_two(at));
    let surface = motion.w > 0.5;
    let place = (at / size * 2.0 - 1.0) * vec2<f32>(1.0, -1.0);
    let far = 1000000.0;
    let sky = written.reproject * vec4<f32>(place * select(1.0, far, steady.x > 0.5), far, 1.0);
    let uv = select((sky.xy / sky.w) * vec2<f32>(0.5, -0.5) + 0.5, at / size - motion.xy, surface);
    let then = select(sky.w, motion.z, surface);
    let inside = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0));
    // Read before any branch on it, as a sample between pixels must be.
    let kept = taa_ycocg(taa_tame(taa_kept(uv)));
    // Whether that was this surface (the sky's held to 60000, as `taa_keep` keeps it), and
    // how far apart the colours kept round it are.
    let around = taa_around(uv, min(then, 60000.0), steady.x < 0.5);
    if !inside {
        return now;
    }
    // Kept within the colours round it, drawn towards their middle until inside. Where the
    // surface is the one it was and stays put the colours are widened by a margin (at most
    // a quarter of white, tamed), so a line thinner than a pixel, which this frame's samples
    // may all miss, stays; none where it moved half a pixel or more, or something arrived or
    // was uncovered, or see-through things cover it: what they or a swaying thing left
    // there is not kept. And no wider than the kept picture is apart round it beyond this
    // frame: a line the samples missed this frame is there in what was kept and not in the
    // frame, but where the light changed (a lamp that moved on, a light put out) the kept
    // colours went with it all together, darkest and brightest, and widen nothing. A margin
    // of its own would hold there what the light left, a margin off the frame, for as long
    // as the view stands still.
    let moved = length((uv - at / size) * size);
    let margin = select(0.0, 0.125, around.same) * (1.0 - smoothstep(0.0, 0.5, moved)) * (1.0 - covered);
    let missed = max(around.spread - (most - least), vec3<f32>(0.0));
    let widen = min(vec3<f32>(margin, 0.5 * margin, 0.5 * margin), missed);
    let middle = 0.5 * (high + low);
    let half = max(0.5 * (high - low) + widen, vec3<f32>(0.00001));
    let off = kept - middle;
    let out = abs(off / half);
    let reach = max(out.x, max(out.y, out.z));
    let held = select(kept, middle + off / reach, reach > 1.0);
    // How much of the new frame goes in: at full strength a thirty-second where the surface
    // stays put, so a still view settles near the average of its eight places (weighed
    // towards the newest, tamed and held, so not exactly on it), up to 0.15 where it moved a pixel or more, which follows sooner; and up
    // to a half where see-through things cover it (mist, falling water: what they show
    // moves by itself, and is not kept long).
    let part = max(mix(0.03125, 0.15, smoothstep(0.0, 1.0, moved)), 0.5 * covered);
    let new_part = max(1.0 - (1.0 - part) * clamp(strength, 0.0, 1.0), 1.0 / (steady.y + 1.0));
    let mixed = mix(held, taa_ycocg(taa_tame(now.rgb)), new_part);
    return vec4<f32>(taa_untame(taa_rgb(mixed)), 1.0);
}
