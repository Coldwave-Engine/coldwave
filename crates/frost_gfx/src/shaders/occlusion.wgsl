// ---- Ambient occlusion (`[render] ao`): what the lit pass reads, and what a `distance`
// pass draws. Besides this block, only `occlusion_map` in `view.wgsl` and the two `if AO`
// lines in `mesh_fragment` (`main.wgsl`) and `ground_fragment` (`terrain.wgsl`) are
// occlusion's. The module also has `AO` before it: whether the pass reads ambient
// occlusion, which shades the light that is everywhere and the sky a metal mirrors, and no
// other light.

// How far ahead each surface of the frame is: a `distance` pass's four bytes a pixel
// (`ahead_bytes`), or one white pixel where the pass reads none. Ambient occlusion's lit
// pass reads it, an outline's hull (`outline.wgsl`) and a speck that fades before a surface
// (`speck_fragment`'s `met`).
@group(0) @binding(8) var ahead_map: texture_2d<f32>;

// How far ahead the surface at pixel `px` of the frame is ([`ahead_bytes`]).
fn ahead_at(px: vec2<i32>) -> f32 {
    return bitcast<f32>(ahead_bits(px));
}

// The bits of [`ahead_at`]: all ones where the pass reads no `distance` (the white pixel).
fn ahead_bits(px: vec2<i32>) -> u32 {
    let last = vec2<i32>(textureDimensions(ahead_map)) - 1;
    let b = vec4<u32>(textureLoad(ahead_map, clamp(px, vec2<i32>(0), last), 0) * 255.0 + 0.5);
    return b.x | (b.y << 8u) | (b.z << 16u) | (b.w << 24u);
}

// How open the pixel at `at`, whose surface is at `world`, is to the light that is
// everywhere, 0 to 1. Ambient occlusion is worked out at half the frame's size each way,
// each of its pixels `h` for the frame's pixel `2h` (`effects/ao.wgsl`), so a pixel lies on
// one of them, or halfway between two or four. Each counts by how near its surface is in
// distance to this one's: one on the pixel's own surface counts whole, two on either side
// of it along a floor seen from low down count alike, and one on a surface behind or
// before it hardly at all, so a thing's shade does not spread onto what is behind it, nor
// the open floor's onto the thing. No threshold: the weights follow the distances smoothly.
fn open(at: vec4<f32>, world: vec3<f32>) -> f32 {
    return opened(at, world).x;
}

// `open`, and how near to this surface the nearest of those it was found on is, from 1 (the
// same) down to 0: what is seen through is not in the distance pass, so what is found at its
// pixel is another's, and shades it (`mesh_fragment`) only as far as it lies on that one.
fn opened(at: vec4<f32>, world: vec3<f32>) -> vec2<f32> {
    // A view model's draws read none: open everywhere (`View3::held_uniform`).
    if view.clock.y > 0.5 {
        return vec2<f32>(1.0);
    }
    let px = vec2<i32>(at.xy);
    let last = vec2<i32>(textureDimensions(occlusion_map)) - 1;
    let low = px / 2;
    let high = min(low + (px & vec2<i32>(1)), last);
    let own = ahead(world);
    // A thousandth of the distance: nearer than that is the same surface.
    let near = max(own * 0.001, 0.000001);
    var sum = 0.0;
    var counted = 0.0;
    var nearest = 0.0;
    for (var i = 0; i < 4; i++) {
        // Not a `select` of vectors of whole numbers, which WebGL2's GLSL has not.
        let h = low + (high - low) * vec2<i32>(i & 1, (i >> 1) & 1);
        let weight = near / (near + abs(ahead_at(h * 2) - own));
        sum += textureLoad(occlusion_map, h, 0).r * weight;
        counted += weight;
        nearest = max(nearest, weight);
    }
    return vec2<f32>(sum / counted, nearest);
}

// How far ahead of the eye `world` is, in metres: its clip space's `w` through a lens with
// perspective, and along the way the eye looks through one with none (an `ortho` eye, whose
// `w` is 1 everywhere).
fn ahead(world: vec3<f32>) -> f32 {
    let row = vec4<f32>(view.clip[0].w, view.clip[1].w, view.clip[2].w, view.clip[3].w);
    if any(row.xyz != vec3<f32>(0.0)) {
        return dot(vec4<f32>(world, 1.0), row);
    }
    let towards = vec3<f32>(view.clip[0].z, view.clip[1].z, view.clip[2].z);
    return abs(dot(world - view.eye.xyz, normalize(towards)));
}

// How many metres behind the see-through surface at `world` the whole surface at its pixel
// is, for a material's `fragment` to read: a water's depth, its foam where it meets the
// shore. From the `distance` pass the graph draws for a game with a material that calls it
// (whole surfaces alone: a see-through thing is not in it); a thousand kilometres where
// nothing is behind, and 0 in a pass that reads no distance.
fn behind(world: vec3<f32>) -> f32 {
    let bits = ahead_bits(vec2<i32>(pixel));
    if bits == 0xffffffffu {
        return 0.0;
    }
    let far = bitcast<f32>(bits);
    return select(1000000.0, max(far - ahead(world), 0.0), far < 1000000.0);
}

// How far ahead of the eye `world` is ([`ahead`]), as a pixel's four bytes: the float
// itself, least byte first, so what reads it (`effects/ao.wgsl`, `outline.wgsl`) loses no
// bit of it.
fn ahead_bytes(world: vec3<f32>) -> vec4<f32> {
    let bits = bitcast<u32>(ahead(world));
    return vec4<f32>(vec4<u32>(bits, bits >> 8u, bits >> 16u, bits >> 24u) & vec4<u32>(255u)) / 255.0;
}

// Whether the pass fills the depth the lit pass then tests (`Mode::fills`): `stage::specialize`
// sets it. It then cuts a masked part a little inside its cutoff. The two passes read one alpha
// to its last bits apart, and a pixel this one kept and the lit pass threw away showed the sky
// through the leaf, white, for the leaf's depth had already hidden what stands behind it. What
// this one leaves out along the edge the lit pass draws, testing depth itself. A 64th is over
// what a card's filter rounds an alpha by: a 256th each way and between two levels.
const FILLS: bool = false;

// What a `distance` pass draws of a mesh that may not hide what is behind it (masked, see-through,
// fading: `Mode::whole`): how far ahead its surface is, where the lit pass draws it whole.
@fragment
fn distance_fragment(corner: Corner) -> @location(0) vec4<f32> {
    return distance_of(corner);
}

// The same, as a function: a pass that writes each surface's motion too calls it
// (`motion.wgsl`).
fn distance_of(corner: Corner) -> vec4<f32> {
    // Levels of detail: in a DITHER module only the door's pixels, as the lit pass draws
    // them, so a distance that fills the meshes' depth hides nothing they leave out.
    if DITHER && !kept(corner.position.xy, corner.emission.w) {
        discard;
    }
    let c = cos(paint.look.x);
    let s = sin(paint.look.x);
    let scaled = corner.uv * paint.uv.xy;
    let uv = vec2<f32>(c * scaled.x + s * scaled.y, c * scaled.y - s * scaled.x) + paint.uv.zw;
    let picture = textureSample(base_picture, paint_sampler, uv);
    // Held as the lit pass holds it (`mesh_fragment`).
    let color = saturate(corner.color);
    let alpha = color.a * picture.a;
    // A see-through thing's cover is its material's say (`fragment`'s alpha), as the lit
    // pass has it; with no material that is the paint's alpha.
    let how = blended(corner.look);
    let see = how > 0.5 || (paint.look.z > 0.5 && how > -0.5);
    // Asked of every pixel and used where it is see-through: a browser refuses the whole
    // module when a material that calls `fwidth` or `dpdx` is called under an `if`.
    thing = corner.own;
    uv2 = corner.uv2;
    origin = corner.origin.xyz;
    let painted = vec4<f32>(linear(color.rgb) * linear(picture.rgb), alpha);
    let covering = fragment(corner.world, normalize(corner.normal), corner.uv, painted, numbers()).a;
    let cover = select(1.0, covering, see) * corner.look.w;
    // Light that is added hides nothing: it leaves no distance.
    let least = paint.glow.w + select(0.0, 0.015625, FILLS);
    if (paint.glow.w > 0.0 && alpha < least) || cover < 0.999 || (how > 1.5 && how < 2.5) {
        discard;
    }
    return ahead_bytes(corner.world);
}

// The same of what is whole, a mesh's or a ground's: no picture and no material is asked, and no
// pixel thrown away, so a card that finds what is hidden first (Apple's) runs it for what shows.
@fragment
fn whole_distance_fragment(corner: Corner) -> @location(0) vec4<f32> {
    return ahead_bytes(corner.world);
}

// ---- End of ambient occlusion.
