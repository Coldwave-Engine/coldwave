// Skinning on the device (`skin.rs`): a posed thing's corner bent by its joints, read by
// `mesh_vertex` and `shadow_vertex` (the one call in `vertex.wgsl` marked GPU skinning), so
// the picture and every shadow map have the same corners. A corner of a skinned mesh has
// four joints and how much each moves it, two texels of its mesh's `skin_corners` (joints,
// then weights); a joint is three texels of the frame's joints (`frame_floats` under the
// sky's rows, `view.wgsl`), the rows of the 3 by 4 matrix that takes a corner of its mesh
// to where the joint has it, worked out on the CPU once a pose. A thing's `skin` is its first joint there plus one; 0 is a thing drawn as
// its mesh is, which reads nothing here. Sums and products as the CPU's posing did them:
// the joints' matrices added by weight, a weight of 0 left out, then the corner placed by
// the sum, its tangent turned by it and its normal as a placement turns one (`turned_normal`
// in `surface.wgsl`: by the sum's inverse transpose where it does not scale every way
// alike), and both made one long again.
//
// Both pictures are rows of SKIN_ROW texels, read whole (no sampler), so WebGL2 reads
// them as the desktop and WebGPU do.

const SKIN_ROW: u32 = 1024u;

@group(1) @binding(11) var skin_corners: texture_2d<f32>;

struct Bent {
    position: vec3<f32>,
    normal: vec3<f32>,
    tangent: vec4<f32>,
}

fn joint_texel(at: u32) -> vec4<f32> {
    return textureLoad(frame_floats, vec2<u32>(at % SKIN_ROW, at / SKIN_ROW + u32(view.atlas.y)), 0);
}

fn corner_texel(at: u32) -> vec4<f32> {
    return textureLoad(skin_corners, vec2<u32>(at % SKIN_ROW, at / SKIN_ROW), 0);
}

fn one_long(v: vec3<f32>) -> vec3<f32> {
    let long = sqrt(dot(v, v));
    return select(v, v / long, long > 0.0);
}

fn bent(corner: u32, word: u32, position: vec3<f32>, normal: vec3<f32>, tangent: vec4<f32>) -> Bent {
    // The instance's word holds its first joint in its low bits (`skin.rs`'s `SKIN_BITS`);
    // over them where it was (`motion.wgsl`), and in its top bit that it is solid (`vertex.wgsl`).
    let skin = word & 0x7ffffu;
    if skin == 0u {
        return Bent(position, normal, tangent);
    }
    let which = corner_texel(corner * 2u);
    let much = corner_texel(corner * 2u + 1u);
    var r0 = vec4<f32>(0.0);
    var r1 = vec4<f32>(0.0);
    var r2 = vec4<f32>(0.0);
    for (var k = 0u; k < 4u; k++) {
        let w = much[k];
        if w != 0.0 {
            let at = (skin - 1u + u32(which[k])) * 3u;
            r0 += w * joint_texel(at);
            r1 += w * joint_texel(at + 1u);
            r2 += w * joint_texel(at + 2u);
        }
    }
    let p = vec4<f32>(position, 1.0);
    let placed = vec3<f32>(dot(r0, p), dot(r1, p), dot(r2, p));
    let turned = one_long(turned_normal(r0.xyz, r1.xyz, r2.xyz, normal));
    let t = tangent.xyz;
    let along = one_long(vec3<f32>(dot(r0.xyz, t), dot(r1.xyz, t), dot(r2.xyz, t)));
    return Bent(placed, turned, vec4<f32>(select(t, along, tangent.w != 0.0), tangent.w));
}
