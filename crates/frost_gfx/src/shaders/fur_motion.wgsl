// ---- A hair's motion (`stage::FUR_MOVED`), in a `distance` pass of a graph with `taa` alone,
// after `motion.wgsl`. There are far more hairs than corners of skin, so a hair goes as the one
// joint goes that moves it most, now and then: nothing where that stands still.

var<private> joint_most: f32;
var<private> joint_which: u32;

// `bent` tells it each joint that moves the corner: how `much`, and `which` of the thing's.
fn hair_joint(much: f32, which: u32) {
    if much > joint_most {
        joint_most = much;
        joint_which = which;
    }
}

// Where joint `at` of the frame's has a corner of its mesh.
fn jointed(at: u32, corner: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(
        dot(joint_texel(at * 3u), corner),
        dot(joint_texel(at * 3u + 1u), corner),
        dot(joint_texel(at * 3u + 2u), corner),
        1.0,
    );
}

// How far from `stood` the hair laid on the body at `laid` was in the frame `taa` kept: what
// lays it over since (wind, its weight) is the same then as now. One `away` past where a corner
// loses its breadth is not asked: a pixel is between corners, so those just past it are.
fn hair_moved(word: u32, away: bool, laid: vec3<f32>, stood: vec3<f32>, row0: vec4<f32>, row1: vec4<f32>, row2: vec4<f32>) -> vec3<f32> {
    let record = record_of(word);
    if away || record == 0u { return vec3<f32>(0.0); }
    let at = u32(view.atlas.w) + (record - 1u) * 4u;
    let said = joint_texel(at + 3u);
    if said.y > 0.5 { return nowhere(stood) - stood; }
    var now = vec4<f32>(laid, 1.0);
    var then = now;
    let skin = word & 0x7ffffu;
    if SKIN && said.x > 0.5 && skin != 0u {
        then = jointed(u32(said.x) - 1u + joint_which, now);
        now = jointed(skin - 1u + joint_which, now);
    }
    return vec3<f32>(dot(joint_texel(at), then), dot(joint_texel(at + 1u), then), dot(joint_texel(at + 2u), then))
        - vec3<f32>(dot(row0, now), dot(row1, now), dot(row2, now));
}

// How far ahead it was is below 0, which says that what covers the pixel here is the fur itself.
@fragment
fn fur_moving_distance_fragment(hair: Hair) -> Moving {
    let ahead = fur_ahead(hair);
    let motion = motion_of(hair.world, hair.world + hair.glow.xyz, true);
    return Moving(ahead, vec4<f32>(motion.xy, -motion.z, motion.w));
}
