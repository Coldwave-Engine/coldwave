// Owns ssr; reads shared View as needed. Its history is `taa`'s, never its own.
// Screen-space reflections (`[render] ssr`, `ssr.rs`), in the module of a pass that traces
// them: what `taa` kept the frame before, its colour with how far ahead each pixel's surface
// was in alpha (`effects/taa_keep.wgsl`), bound beside a flat mirror's target in group 3.
// Read by whole pixels, so it needs no sampler of its own.
@group(3) @binding(1) var kept_map: texture_2d<f32>;

// How many places along a ray are tested at most, evenly across the screen it crosses (one
// each six pixels it crosses, at least six), and how many halvings then find where it went
// behind a surface.
const SSR_STEPS: i32 = 32;
const SSR_HALVINGS: i32 = 5;
// The roughness from which a surface reads less of what the screen shows, and the one at
// which it reads none: its reflection is then the sky's or a probe's, wide and soft.
const SSR_SHARP: f32 = 0.3;
const SSR_DULL: f32 = 0.6;

// How far ahead of the eye the surface kept at pixel `px` was (60000 for the sky; a thing's
// that moved is kept below -2, `effects/taa_keep.wgsl`), whatever see-through things covered it,
// where it is kept from -1 to 0: what stands in mist or behind a glow is mirrored as the screen
// shows it, through them.
fn ssr_ahead(px: vec2<i32>) -> f32 {
    let last = vec2<i32>(textureDimensions(kept_map)) - 1;
    let ahead = textureLoad(kept_map, clamp(px, vec2<i32>(0), last), 0).a;
    return select(select(ahead, -1.0 / ahead - 1.0, ahead < 0.0), -2.0 - ahead, ahead < -1.5);
}

// A number from 0 to 1 that changes from pixel to pixel and frame to frame, so the eight
// frames `taa` averages each start a ray at another place (Jimenez's gradient noise).
fn ssr_noise(p: vec2<f32>) -> f32 {
    let q = p + view.moved.xy * 5779.0;
    return fract(52.9829189 * fract(dot(q, vec2<f32>(0.06711056, 0.00583715))));
}

// What the screen shows a surface at `world` facing `n`, seen from the way `seen`: the light
// that comes to it along its reflection (rgb, linear) and how much of its reflection that
// stands for (a, 0 to 1). The ray is followed through the frame `taa` kept, through that
// frame's camera (`view.before`), so the picture and the distances it is tested against are
// the same frame's: from the surface, across the screen in even steps, until it is behind a
// kept surface by no more than that surface's thickness (a tenth of a metre, a fiftieth of
// its distance, or the ray's own step, whichever is most), then found more closely by
// halving. It reads less near the screen's edges, at the end of its reach, and on rougher
// surfaces, which read it softer: five pixels round the hit, as far apart as the cone the
// roughness opens over the way the ray went. Nothing in the first frame after a cut, for a
// view model's draws, through a lens with no perspective, or on a surface past `SSR_DULL`.
fn traced(world: vec3<f32>, n: vec3<f32>, seen: vec3<f32>, rough: f32) -> vec4<f32> {
    let sharp = 1.0 - smoothstep(SSR_SHARP, SSR_DULL, rough);
    let row = vec4<f32>(view.before[0].w, view.before[1].w, view.before[2].w, view.before[3].w);
    if view.moved.w < 0.5 || view.clock.y > 0.5 || sharp <= 0.0 || all(row.xyz == vec3<f32>(0.0)) {
        return vec4<f32>(0.0);
    }
    let size = vec2<f32>(textureDimensions(kept_map));
    let ray = reflect(-seen, n);
    let start = world + n * 0.02;
    // As far as 100 metres, cut where it would come nearer the kept eye than 5 cm.
    let a = view.before * vec4<f32>(start, 1.0);
    var b = view.before * vec4<f32>(start + ray * 100.0, 1.0);
    var reach = 1.0;
    if b.w < 0.05 {
        reach = (a.w - 0.05) / max(a.w - b.w, 0.0001);
        b = mix(a, b, reach);
    }
    if a.w <= 0.05 {
        return vec4<f32>(0.0);
    }
    // In the kept frame's pixels, and one over how far ahead, which both fall evenly
    // across the screen.
    let s0 = (a.xy / a.w * vec2<f32>(0.5, -0.5) + 0.5) * size;
    let s1 = (b.xy / b.w * vec2<f32>(0.5, -0.5) + 0.5) * size;
    let k0 = 1.0 / a.w;
    let k1 = 1.0 / b.w;
    let d = s1 - s0;
    // Where it leaves the screen.
    var end = 1.0;
    if d.x > 0.0 { end = min(end, (size.x - s0.x) / d.x); }
    if d.x < 0.0 { end = min(end, -s0.x / d.x); }
    if d.y > 0.0 { end = min(end, (size.y - s0.y) / d.y); }
    if d.y < 0.0 { end = min(end, -s0.y / d.y); }
    let pixels = length(d) * end;
    if pixels < 2.0 {
        return vec4<f32>(0.0);
    }
    // From a pixel and a half off, so the surface does not find itself.
    let first = 1.5 / length(d);
    let steps = clamp(i32(pixels / 6.0), 6, SSR_STEPS);
    let step = (end - first) / f32(steps);
    var t = first + step * ssr_noise(s0);
    var before = first;
    var found = -1.0;
    for (var i = 0; i < steps; i++) {
        let ahead = 1.0 / mix(k0, k1, t);
        let kept = ssr_ahead(vec2<i32>(s0 + d * t));
        let span = abs(ahead - 1.0 / mix(k0, k1, before));
        if ahead > kept && ahead - kept < max(max(0.1, 0.02 * kept), span) {
            found = t;
            break;
        }
        before = t;
        t += step;
    }
    if found < 0.0 {
        return vec4<f32>(0.0);
    }
    var low = before;
    var high = found;
    for (var i = 0; i < SSR_HALVINGS; i++) {
        let middle = 0.5 * (low + high);
        if 1.0 / mix(k0, k1, middle) > ssr_ahead(vec2<i32>(s0 + d * middle)) {
            high = middle;
        } else {
            low = middle;
        }
    }
    let hit = s0 + d * high;
    // Softer as the surface is rougher: the cone its roughness opens, over the pixels the
    // ray crossed, turned from pixel to pixel so `taa` smooths it into a blur.
    let radius = min(rough * rough * length(d) * high * 0.5, 24.0);
    let turn = 6.2831853 * ssr_noise(hit.yx);
    let across = vec2<f32>(cos(turn), sin(turn)) * radius;
    let up = vec2<f32>(-across.y, across.x);
    let last = vec2<i32>(size) - 1;
    let taps = array<vec2<f32>, 5>(vec2<f32>(0.0), across, -across, up, -up);
    var shown = vec3<f32>(0.0);
    for (var i = 0; i < 5; i++) {
        let px = clamp(vec2<i32>(hit + taps[i]), vec2<i32>(0), last);
        shown += textureLoad(kept_map, px, 0).rgb * select(0.15, 0.4, i == 0);
    }
    // What an 8-bit pass drew is encoded: its light back in linear terms.
    let light = select(linear(min(shown, vec3<f32>(1.0))), shown, HDR);
    let uv = hit / size;
    let edge = smoothstep(0.0, 0.06, min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y)));
    let far = 1.0 - smoothstep(0.75, 1.0, high * reach);
    return vec4<f32>(light, sharp * edge * far);
}
