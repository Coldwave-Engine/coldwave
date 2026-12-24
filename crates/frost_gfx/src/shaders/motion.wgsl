// ---- Motion (`steady.rs`): what a `distance` pass of a graph with `taa` writes beside how
// far ahead each surface is. Only in its pipelines' modules (`stage::specialize`), whose
// vertex functions also place each corner where it was (`earlier`).

// Whether the module's material reads the clock: `stage::specialize` sets it.
const CLOCKED: bool = false;

// Which record of what moved is the drawn part's (`run/moves.rs`), plus one: 0, none.
fn record_of(word: u32) -> u32 {
    let said = word & 0x7fffffffu;
    if SKIN { return said >> 19u; }
    return said;
}

// Where a corner that was not there then was: two frames aside, where `taa` has no picture.
fn nowhere(world: vec3<f32>) -> vec3<f32> {
    let across = vec3<f32>(view.before[0].x, view.before[1].x, view.before[2].x);
    let ahead_then = (view.before * vec4<f32>(world, 1.0)).w;
    return world + across * (4.0 * ahead_then / dot(across, across));
}

// Where the corner now at `world` was in the frame `taa` kept: placed by the rows its thing
// had then, bent by the joints it had then, and by its material's `vertex` at that frame's
// clock. `rest` is the corner in its mesh, `placed` where this frame's rows put it.
fn earlier(index: u32, word: u32, rest: vec3<f32>, placed: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let record = record_of(word);
    if record == 0u && !CLOCKED { return world; }
    var then = placed;
    let here = origin;
    if record != 0u {
        let at = u32(view.atlas.w) + (record - 1u) * 4u;
        let said = joint_texel(at + 3u);
        if said.y > 0.5 { return nowhere(world); }
        var corner = rest;
        if SKIN {
            corner = bent(index, u32(said.x), rest, vec3<f32>(0.0), vec4<f32>(0.0)).position;
        }
        let p = vec4<f32>(corner, 1.0);
        let row0 = joint_texel(at);
        let row1 = joint_texel(at + 1u);
        let row2 = joint_texel(at + 2u);
        then = vec3<f32>(dot(row0, p), dot(row1, p), dot(row2, p));
        origin = vec3<f32>(row0.w, row1.w, row2.w);
    }
    ago = view.moved.z;
    then = vertex(then, numbers());
    ago = 0.0;
    origin = here;
    return then;
}

// What such a pass writes: how far ahead the surface is (`ahead_bytes`), and its motion.
struct Moving {
    @location(0) ahead: vec4<f32>,
    @location(1) motion: vec4<f32>,
}

// How far the pixel's surface moved since the frame `taa` kept, as a part of the frame
// across and down (where it was is where it is less this); how far ahead of the eye it was
// then (with perspective); and how far ahead it is, below 0 where the thing itself moved and
// not the camera alone. A pixel with no surface keeps the zeros it is cleared to, and `taa`
// follows it by the cameras alone; a point that was behind the eye was two frames away,
// outside that frame.
fn motion(corner: Corner) -> vec4<f32> {
    return motion_of(corner.world, corner.then, corner.tangent.w > 0.5);
}

fn motion_of(world: vec3<f32>, was: vec3<f32>, thing: bool) -> vec4<f32> {
    let now = view.clip * vec4<f32>(world, 1.0);
    let then = view.before * vec4<f32>(was, 1.0);
    // What a half float holds, and more than nothing.
    let far = clamp(ahead(world), 0.0001, 60000.0);
    // By itself: a thing with a record, by more than a thirtieth of a pixel or so, which no
    // rounding is. What a material moves by the clock is followed and not marked so.
    let off = was - world;
    let by_itself = thing && dot(off, off) > 0.000000001 * far * far;
    let signed = select(far, -far, by_itself);
    if then.w <= 0.0 {
        return vec4<f32>(2.0, 2.0, 0.0, signed);
    }
    // Where it is now as a frame not moved aside shows it, less where it was then.
    let moved = now.xy / now.w - view.moved.xy - then.xy / then.w;
    return vec4<f32>(moved * vec2<f32>(0.5, -0.5), then.w, signed);
}

@fragment
fn moving_distance_fragment(corner: Corner) -> Moving {
    return Moving(distance_of(corner), motion(corner));
}

// The same of what is whole (`whole_distance_fragment`).
@fragment
fn whole_moving_distance_fragment(corner: Corner) -> Moving {
    return Moving(ahead_bytes(corner.world), motion(corner));
}
