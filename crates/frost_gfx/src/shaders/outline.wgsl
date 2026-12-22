// Owns outline; reads shared View/paint as needed. No clock or history.
// An outline's hull (`outlines.rs`): the thing drawn again in its outline's colour, only the
// faces turned away from the eye, each corner pushed out along its smoothed normal (the
// cook's seams, `hull.rs`) so every face stands its outline's width in units of the frame
// off its own: the same width along an edge, and at any distance.
//
// What hides it is not the depth test but how far ahead each whole surface of the frame is
// (`ahead_at`, a `distance` pass's, `Graph::outlined`). A pixel of the hull is drawn unless
// what is there stands before the surface it outlines by more than either could come nearer
// across the line's width: a post before a crate hides the crate's line, and a floor the
// crate stands on does not, so the line runs along its foot and down its edges to it.
// That also lets the hull over the thing's own sides seen edge on, so it is drawn twice:
// before its thing, which then covers what it drew over the thing, and after it (`AFTER`),
// where it writes the depth of the line (nothing drawn later at that depth or farther covers
// it, whatever the order of the draws) and its colour only where its own surface is not
// hidden at all, as where one part of a thing stands before another.
// Only this module's pipelines have it: a game with no outline compiles nothing of it.

// Whether this is the hull drawn after its thing.
const AFTER: bool = false;

struct Rim {
    @builtin(position) position: vec4<f32>,
    // The surface it outlines, where the hull's corner came from.
    @location(0) world: vec3<f32>,
    // Its colour (sRGB from 0 to 1), and in `w` the screen door it is seen through.
    @location(1) @interpolate(flat) color: vec4<f32>,
    // Its width in units of the frame.
    @location(2) @interpolate(flat) width: f32,
}

struct Line {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@vertex
fn outline_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) rest: vec3<f32>,
    @location(1) face: vec3<f32>,
    @location(3) row0: vec4<f32>,
    @location(4) row1: vec4<f32>,
    @location(5) row2: vec4<f32>,
    @location(8) own: vec4<f32>,
    @location(11) emission: vec4<f32>,
    @location(12) outline: vec4<f32>,
    @location(13) skin: u32,
    @location(14) smoothed: vec3<f32>,
) -> Rim {
    thing = own;
    origin = vec3<f32>(row0.w, row1.w, row2.w);
    // Bent by its joints as the lit pass bends it, both normals with it.
    var position = rest;
    var normal = smoothed;
    var its = face;
    if SKIN {
        let skinned = bent(index, skin, rest, smoothed, vec4<f32>(face, 0.0));
        position = skinned.position;
        normal = skinned.normal;
        its = skinned.tangent.xyz;
    }
    let p = vec4<f32>(position, 1.0);
    let placed = vec3<f32>(dot(row0, p), dot(row1, p), dot(row2, p));
    let world = vertex(placed, numbers());
    let out = normalize(turned_normal(row0.xyz, row1.xyz, row2.xyz, normal));
    let faced = normalize(turned_normal(row0.xyz, row1.xyz, row2.xyz, its));
    // Pushed out in the world as far as `width` units of the frame are wide there, along
    // its smoothed normal made as long as moves its own face that far: a box's corner along
    // its diagonal by the square root of three, so every face of the hull stands the same
    // way off its own (a mitre). Where a face is seen edge on, at the thing's outline, it
    // moves the width on the frame; one seen aslant moves less and its edge as much as both.
    let clip = view.clip * vec4<f32>(world, 1.0);
    let mitre = 1.0 / max(dot(out, faced), 0.4);
    let lifted = world + out * (mitre * outline.x * view.frame_pixel.z * clip.w);
    return Rim(view.clip * vec4<f32>(lifted, 1.0), world, vec4<f32>(outline.yzw, emission.w), outline.x);
}

@fragment
fn outline_fragment(rim: Rim) -> Line {
    // How far ahead the surface it outlines is.
    let own = ahead(rim.world);
    // Through its thing's screen door (`screen.wgsl`), so it fades with it.
    if DITHER && !kept(rim.position.xy, rim.color.w) {
        discard;
    }
    // What is at this pixel, and how much nearer or farther what is beside it is, each way.
    let px = vec2<i32>(rim.position.xy);
    let there = ahead_at(px);
    let across = max(abs(ahead_at(px + vec2<i32>(1, 0)) - there), abs(ahead_at(px - vec2<i32>(1, 0)) - there));
    let up = max(abs(ahead_at(px + vec2<i32>(0, 1)) - there), abs(ahead_at(px - vec2<i32>(0, 1)) - there));
    // A pass with no surfaces to read (one white pixel, not a number) draws no hull. Else it
    // is hidden where what is there stands before the surface it outlines by more than it
    // comes nearer across the line's width and a pixel, and a thousandth of the way: a floor
    // a thing stands on does not hide the line along its foot, a post before it does. A step
    // beside the pixel, or a surface seen more edge on than about 14 degrees, counts as that
    // (four pixels of the world there a pixel). What this lets the hull draw over its own
    // thing, the thing covers, drawn after it. No derivative is asked: each backend takes
    // its own, and a line would part on a pixel where they differ. The surfaces are read a
    // pixel of the picture apart and the line's width is in units of the frame, so the
    // step is counted a unit of the frame across: the picture's pixels to one, times it.
    // A picture of any size then hides the same of the line.
    let pixel = 4.0 * view.frame_pixel.z * own;
    let scene = min(max(across, up) * view.frame_pixel.w, pixel);
    let reach = (rim.width + 1.0) * scene + own * 0.001;
    if there != there || there < own - reach {
        discard;
    }
    // After its thing, coloured only where nothing at all stands before its own surface
    // (premultiplied: a pixel it does not colour is left as it is).
    var cover = 1.0;
    if AFTER && there < own - own * 0.001 {
        cover = 0.0;
    }
    // At the nearer of the two, a hair nearer still: what is drawn later where it is, the
    // floor under a line along a thing's foot, does not cover it.
    let nearer = min(own, there) * (1.0 - 1.0 / 4096.0);
    let eye = view.eye.xyz;
    let deep = view.clip * vec4<f32>(eye + (rim.world - eye) * (nearer / max(own, 1e-6)), 1.0);
    var depth = deep.z / deep.w;
    // No perspective: `ahead` is along the way the eye looks, and so is depth.
    if all(vec3<f32>(view.clip[0].w, view.clip[1].w, view.clip[2].w) == vec3<f32>(0.0)) {
        let towards = vec3<f32>(view.clip[0].z, view.clip[1].z, view.clip[2].z);
        let lens = view.clip * vec4<f32>(rim.world, 1.0);
        depth = lens.z / lens.w + (own - nearer) * length(towards);
    }
    // Its colour, faded into haze or the air as the surface it outlines is.
    let colour = rim.color.rgb;
    var lit: vec3<f32>;
    if PHYSICAL && view.atmosphere.x > 0.5 {
        let fogged = sky_fog(linear(colour), rim.world);
        lit = select(encoded(min(fogged, vec3<f32>(1.0))), fogged, HDR);
    } else if HDR {
        lit = hazed(linear(colour), rim.world);
    } else {
        lit = hazed(colour, rim.world);
    }
    return Line(vec4<f32>(lit, 1.0) * cover, depth);
}
