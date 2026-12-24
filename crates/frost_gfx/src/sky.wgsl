// The sky: what a frame graph's `sky` pass draws, one triangle over its whole target. The
// ray through a pixel is the eye's ahead plus its right and up times the pixel's place in
// clip space, so no size of the target is needed; its height picks a colour between the
// horizon and the zenith above it and the ground below, and the sun is a disc and a halo
// around the way to it. Everything is worked out by the engine on the CPU (a `Sky`'s time
// in the renderer's `sky.rs`) and handed here as sRGB from 0 to 1, mixed as it is: only
// sums, products and one square root, the same arithmetic on every backend.
//
// A pass of meshes that draws it itself (`run/sky.rs`) tests it against depth, reversed: its
// first three corners are as far as depth goes, so it shows where nothing was drawn; the
// next three are the nearest there is, so it shows everywhere.

struct Seen {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
}

@vertex
fn sky_vertex(@builtin(vertex_index) index: u32) -> Seen {
    // (-1, -1), (3, -1), (-1, 3): one triangle over the whole target.
    let corner = index % 3u;
    let x = f32(i32(corner & 1u) * 4 - 1);
    let y = f32(i32(corner >> 1u) * 4 - 1);
    return Seen(vec4<f32>(x, y, f32(index / 3u), 1.0), vec2<f32>(x, y));
}

@fragment
fn sky_fragment(seen: Seen) -> @location(0) vec4<f32> {
    let ray = view.sky[0].xyz + seen.at.x * view.sky[1].xyz + seen.at.y * view.sky[2].xyz;
    let long = max(sqrt(dot(ray, ray)), 0.000001);
    // The radians a fragment spans, by how far `at` moves from one row to the next.
    let spread = sqrt(dot(view.sky[2].xyz, view.sky[2].xyz)) * abs(dpdy(seen.at.y));
    if view.atmosphere.x > 0.5 {
        let radiance = sky_radiance(ray / long, spread);
        if HDR { return vec4<f32>(radiance, 1.0); }
        return vec4<f32>(encoded(min(radiance, vec3<f32>(1.0))), 1.0);
    }
    let height = ray.y / long;
    // Above the horizon the zenith comes in fast and then slowly; below, the ground at once.
    let low = 1.0 - clamp(height, 0.0, 1.0);
    let above = mix(view.sky[4].rgb, view.sky[3].rgb, 1.0 - low * low * low);
    // With haze the world's edge fades into the horizon, so below it is the horizon too.
    let ground = select(view.sky[5].rgb, view.sky[4].rgb, view.haze.z > 0.5);
    let under = mix(view.sky[4].rgb, ground, clamp(-height * 12.0, 0.0, 1.0));
    var colour = select(above, under, height < 0.0);
    // The sun: a disc of about a degree and a half, and a halo that fades as a fourth power.
    let facing = dot(ray, view.sky[6].xyz) / long;
    let disc = clamp((facing - 0.99960) / 0.00015, 0.0, 1.0);
    let near = clamp((facing - 0.9) / 0.1, 0.0, 1.0);
    let halo = near * near * near * near * 0.45;
    colour += view.sky[7].rgb * (disc + halo);
    if HDR {
        let light = select(pow((colour + 0.055) / 1.055, vec3<f32>(2.4)), colour / 12.92, colour <= vec3<f32>(0.04045));
        return vec4<f32>(light, 1.0);
    }
    return vec4<f32>(min(colour, vec3<f32>(1.0)), 1.0);
}
