// Owns impostor; reads shared View as needed. No clock or history.
// Models drawn from their far pictures (`MeshDraw::impostors`, `impostor.rs`): a mesh whose
// corners are not points of a model but places of it, four corners a place for the square it
// is drawn as and ten for the card its shadow is cast from. Each corner says where its place
// stands and how; this works out, in every pass, whether the place is drawn so there, and
// then where the corner is.
//
// Only in the modules of the twins that draw far places (`Mode::impostors`), where the two
// vertex functions here have a model's names and the fragments ask this for what a far
// place has another way (`impostor.rs`'s `NAMES`, `PIXEL` and `PICTURE`): every other
// module has none of it.
//
// A corner of a place (`impostor::square` and `card` write them):
//   its position   where it stands (its model's origin), in the drawn thing's frame
//   normal         its own up axis there, one long
//   tangent        the way from there to the middle of its model's box; then half as wide as
//                  that box, a part of how far its frames reach
//   colour         bytes: the frames a side of its pictures; 1 for a corner of the shadow's
//                  card; 1 where its turn's sine is below 0; the alpha of its model's corners
//   uv             a square's corner: its turn about up (its cosine), and its half width, below
//                  0 on the left; a card's: how far up its axis from its middle, and how far aside
//   uv2            a square's corner: its half height, below 0 at the bottom; a card's: how
//                  far along its length it is spread under a sun right above it. Then the
//                  longest side of its box, as it stands
// and of the draw, of places that choose themselves (`impostor::Asked`): `shift` how far ahead
// one of a metre is as large as the kind's size, and the kind's far end (0: none); `emission`
// the band about that size where the model is drawn too, from where on it ends, and 1 where
// the two share the band's pixels through the door, 0 where both are whole. A draw whose
// `shift` is 0 is one place the processor chose, through the door its `emission` says.

// What a corner of a far place comes to.
struct Impostor {
    // Where it is in the world; every corner of a place not drawn is at one point.
    world: vec3<f32>,
    // Where the place stands, and the corner on its square, -1 to 1 either way.
    origin: vec3<f32>,
    uv: vec2<f32>,
    // Its own up and its own x in the world, what its pictures' normals are along, and the
    // way it is seen, in its model's frame, as long as its model is wide (`deep`).
    normal: vec3<f32>,
    tangent: vec3<f32>,
    seen: vec3<f32>,
    // The screen door it is seen through (`screen.wgsl`).
    door: f32,
    // How far its frames reach from its middle, in the world, and how many frames a side
    // its pictures have.
    reach: f32,
    frames: f32,
}

// A direction of the drawn thing's frame in the world.
fn impostor_turned(row0: vec4<f32>, row1: vec4<f32>, row2: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(row0.xyz, v), dot(row1.xyz, v), dot(row2.xyz, v));
}

// `v` (flat: no y) stood on a place whose up is `up` (y at least 0): turned by the shortest
// turn from straight up to it.
fn impostor_stood(up: vec3<f32>, v: vec2<f32>) -> vec3<f32> {
    let t = up.x * v.x + up.z * v.y;
    let k = t / (1.0 + up.y);
    return vec3<f32>(v.x - up.x * k, -t, v.y - up.z * k);
}

fn impostor_corner(
    casting: bool,
    rest: vec3<f32>,
    axis: vec3<f32>,
    stands: vec4<f32>,
    color: vec4<u32>,
    uvs: vec4<f32>,
    row0: vec4<f32>,
    row1: vec4<f32>,
    row2: vec4<f32>,
    asked: vec4<f32>,
    shift: vec2<f32>,
) -> Impostor {
    let p = vec4<f32>(rest, 1.0);
    let origin = vec3<f32>(dot(row0, p), dot(row1, p), dot(row2, p));
    var middle = origin + impostor_turned(row0, row1, row2, stands.xyz);
    var out: Impostor;
    out.world = middle;
    out.origin = origin;
    out.uv = vec2<f32>(0.0);
    out.normal = vec3<f32>(0.0, 1.0, 0.0);
    out.tangent = vec3<f32>(1.0, 0.0, 0.0);
    out.seen = vec3<f32>(0.0, 0.0, 1.0);
    out.door = asked.w;
    out.reach = 0.0;
    out.frames = 2.0;
    let card = color.y == 1u;
    // A square is the picture's, a card the shadows'.
    if card != casting {
        return out;
    }
    // The place's own axes in the drawn thing's frame, then in the world.
    let flip = select(1.0, -1.0, axis.y < 0.0);
    let up = axis * flip;
    let c = select(clamp(uvs.x, -1.0, 1.0), 1.0, card);
    let s = sqrt(1.0 - c * c) * select(1.0, -1.0, color.z == 1u);
    let x = impostor_turned(row0, row1, row2, impostor_stood(up, vec2<f32>(c, -flip * s)));
    let y = impostor_turned(row0, row1, row2, axis);
    let z = impostor_turned(row0, row1, row2, impostor_stood(up, vec2<f32>(s, flip * c)));
    // How much of it is left by its kind's far end: it shrinks into the ground, never thins.
    var left = 1.0;
    if shift.x > 0.0 {
        // Its size in the picture, one where it changes, as a thing's level is chosen
        // (`lods.rs`): its longest side as if it stood upright at its middle.
        let ahead_of_eye = view.clip[0].w * middle.x + view.clip[1].w * middle.y + view.clip[2].w * middle.z + view.clip[3].w;
        let size = select(2.0, uvs.w * length(y) * shift.x / ahead_of_eye, ahead_of_eye > 0.0);
        if size >= 1.0 + asked.x {
            return out;
        }
        if size > 1.0 - asked.x {
            // Within a band of its size both are drawn, the model through the door's other part.
            out.door = -asked.z * (2.0 + (size - 1.0 + asked.x) / (2.0 * asked.x));
        }
        if shift.y > 0.0 {
            left = clamp((shift.y - distance(origin, view.eye.xyz)) / max(shift.y - asked.y, 1e-6), 0.0, 1.0);
            if left <= 0.0 {
                return out;
            }
        }
    }
    middle = origin + (middle - origin) * left;
    if card {
        // The shadow's card: on the place's own up axis, turned across the sun's way, bent
        // from the sun as far as it is wide there (the model's far side: the square is lit
        // before it). The more the sun looks down that axis the more its heights are spread
        // along what is left of the axis across the sun, as far as the model is wide: a
        // crown seen from above is as long as it is wide.
        let from_sun = normalize(view.sun.xyz);
        let wide = length(x);
        let way = normalize(y);
        var across = cross(way, from_sun);
        if dot(across, across) < 1e-8 {
            across = x;
        }
        across = normalize(across);
        let along = cross(from_sun, across);
        let off = y * uvs.x + across * (uvs.y * wide) + along * (uvs.z * wide * abs(dot(way, from_sun))) + from_sun * (abs(uvs.y) * wide);
        out.world = middle + off * left;
        return out;
    }
    // The square: turned to the eye in its model's frame, but never to look up at it from
    // under the ground, so its foot stands where its model's does.
    let wide = abs(uvs.y);
    let tall = abs(uvs.z);
    let eye = view.eye.xyz - middle;
    var seen = vec3<f32>(dot(eye, x) / dot(x, x), dot(eye, y) / dot(y, y), dot(eye, z) / dot(z, z));
    seen = seen * vec3<f32>(tall, wide, tall);
    seen.y = max(seen.y, 0.0);
    seen = normalize(seen + vec3<f32>(0.0, 1e-20, 0.0));
    let right = impostor_right(seen);
    let corner = vec2<f32>(sign(uvs.y), sign(uvs.z));
    let off = (right * corner.x + cross(seen, right) * corner.y) * vec3<f32>(wide, tall, wide);
    out.world = middle + (x * off.x + y * off.y + z * off.z) * left;
    out.uv = corner;
    out.seen = seen * stands.w;
    out.reach = wide * length(x) * left;
    out.frames = f32(color.x);
    out.normal = normalize(y);
    out.tangent = normalize(x);
    return out;
}

// The corner every pass draws a far place's square from: its own door, and no material
// moving it. In place of where it was then it says the way it is seen.
@vertex
fn impostor_vertex(
    @location(0) rest: vec3<f32>,
    @location(1) axis: vec3<f32>,
    @location(2) color: vec4<u32>,
    @location(7) uvs: vec4<f32>,
    @location(9) stands: vec4<f32>,
    @location(3) row0: vec4<f32>,
    @location(4) row1: vec4<f32>,
    @location(5) row2: vec4<f32>,
    @location(6) tint: vec4<u32>,
    @location(8) own: vec4<f32>,
    @location(10) look: vec4<f32>,
    @location(11) emission: vec4<f32>,
    @location(15) shift: vec2<f32>,
) -> Corner {
    let far = impostor_corner(false, rest, axis, stands, color, uvs, row0, row1, row2, emission, shift);
    let at = view.clip * vec4<f32>(far.world, 1.0);
    let glow = select(emission.xyz, vec3<f32>(0.0), shift.x > 0.0);
    return Corner(at, far.world, far.normal, unorm8(tint), far.uv, own, vec4<f32>(far.tangent, 1.0), look, vec4<f32>(glow, far.door), vec2<f32>(far.reach, far.frames), far.seen, vec4<f32>(far.origin, unorm8(color).a));
}

// And the corner of the card its shadow is cast from, in the sun's maps.
@vertex
fn impostor_shadow_vertex(
    @location(0) rest: vec3<f32>,
    @location(1) axis: vec3<f32>,
    @location(2) color: vec4<u32>,
    @location(7) uvs: vec4<f32>,
    @location(9) stands: vec4<f32>,
    @location(3) row0: vec4<f32>,
    @location(4) row1: vec4<f32>,
    @location(5) row2: vec4<f32>,
    @location(11) emission: vec4<f32>,
    @location(15) shift: vec2<f32>,
) -> @builtin(position) vec4<f32> {
    let far = impostor_corner(true, rest, axis, stands, color, uvs, row0, row1, row2, emission, shift);
    return view.shadow * vec4<f32>(far.world, 1.0);
}

// How much of the sun's light a far place's pixel takes as `lit` lights it.
var<private> sun_part: f32 = 1.0;

// What its frames say of the pixel beside its colour (`impostor_picture`): its normal in its
// model's frame, as short as the leaves under it face apart, and its second uvs' v.
var<private> far_normal: vec3<f32>;
var<private> far_second: f32;

// Whether its light goes by that normal, and not by one its material wrote.
var<private> far_faced: bool = true;

// Where its model's surface is taken to be at a pixel of its square, for its material to read:
// before the square, toward the eye, half as far as a round model as wide as it reaches there.
// So what a material finds by the way from its thing's `origin` turns round a crown.
fn impostor_surface(corner: Corner) -> vec3<f32> {
    let deep = length(corner.then);
    let seen = corner.then / deep;
    let x = normalize(corner.tangent.xyz);
    let y = normalize(corner.normal);
    let aside = corner.uv.x / deep;
    let before = 0.5 * deep * corner.uv2.x * sqrt(max(1.0 - aside * aside, 0.0));
    return corner.world + (x * seen.x + y * seen.y + cross(x, y) * seen.z) * before;
}

// The normal its material is told: `n`, or the other way where the leaf at the pixel faces away
// from the eye, whose normal (`bent`) the cook turned round and made next to nothing.
fn impostor_normal(n: vec3<f32>, bent: vec3<f32>) -> vec3<f32> {
    return select(n, -n, dot(bent, bent) < 0.04);
}

// The way frame `at` of `frames` a side was drawn from, in the model's frame (`far.rs`'s
// `towards`).
fn impostor_towards(at: vec2<f32>, frames: f32) -> vec3<f32> {
    let e = at / (frames - 1.0) * 2.0 - 1.0;
    let x = (e.x + e.y) * 0.5;
    let z = (e.x - e.y) * 0.5;
    return normalize(vec3<f32>(x, max(1.0 - abs(x) - abs(z), 0.0), z));
}

// The right of a picture seen from `towards`: along the ground (`far.rs`'s `axes`).
fn impostor_right(towards: vec3<f32>) -> vec3<f32> {
    let along = vec2<f32>(towards.z, -towards.x);
    let long = dot(along, along);
    if long < 1e-12 {
        return vec3<f32>(1.0, 0.0, 0.0);
    }
    let one = along / sqrt(long);
    return vec3<f32>(one.x, 0.0, one.y);
}

// Where in its pictures frame `at` has the point `p` of the model (its reach one long).
fn impostor_frame(at: vec2<f32>, frames: f32, p: vec3<f32>) -> vec2<f32> {
    let towards = impostor_towards(at, frames);
    let right = impostor_right(towards);
    let on = vec2<f32>(dot(p, right), -dot(p, cross(towards, right)));
    // Never into the frame beside it: half a pixel of its own is nothing.
    return (at + clamp(on * 0.5 + 0.5, vec2<f32>(0.01), vec2<f32>(0.99))) / frames;
}

// What a far place shows at a pixel: one of the three frames round the way it is seen, each at
// as many pixels, strewn, as it is near, so going round it nothing jumps and it keeps the
// detail one frame has, which the mean of three has not. Its alpha is how much of the pixel
// the frame covers.
fn impostor_picture(corner: Corner) -> vec4<f32> {
    let frames = corner.uv2.y;
    let seen = normalize(corner.then);
    let right = impostor_right(seen);
    // What is seen there is taken to stand on the model's own axis (as if it leaned back, for
    // an eye more than 45 degrees above it): its trunk and the middle of its crown are then in
    // one place in all three frames.
    let back = min(seen.y / max(length(seen.xz), 1e-6), 1.0);
    let p = right * corner.uv.x + (cross(seen, right) + seen * back) * corner.uv.y;
    let flat = seen.xz / max(abs(seen.x) + seen.y + abs(seen.z), 1e-20);
    let on = clamp((vec2<f32>(flat.x + flat.y, flat.x - flat.y) * 0.5 + 0.5) * (frames - 1.0), vec2<f32>(0.0), vec2<f32>(frames - 1.0));
    let first = min(floor(on), vec2<f32>(frames - 2.0));
    let part = on - first;
    let beside = select(vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), part.x > part.y);
    var weights = vec3<f32>(1.0 - max(part.x, part.y), abs(part.x - part.y), min(part.x, part.y));
    // The nearest at most of them.
    weights *= weights * weights;
    weights /= weights.x + weights.y + weights.z;
    let a = impostor_frame(first, frames, p);
    let b = impostor_frame(first + beside, frames, p);
    let c = impostor_frame(first + 1.0, frames, p);
    // Another place in the grain than the pixel's door (`screen.wgsl`).
    let grain = door_grain(corner.position.xy + vec2<f32>(57.0, 113.0));
    let pick = select(select(c, b, grain < weights.x + weights.y), a, grain < weights.x);
    // The frames lie apart in one picture, so its level is by how one runs, half a level finer.
    let across = dpdx(a) * 0.7;
    let down = dpdy(a) * 0.7;
    let whole = textureSampleGrad(normal_picture, normal_sampler, pick, across, down);
    far_normal = whole.xyz * 2.0 - 1.0;
    far_second = whole.a;
    return textureSampleGrad(base_picture, paint_sampler, pick, across, down);
}

// Where the sun's shadows are looked up for a far place's pixel. Its square stands in the
// middle of its model, in the shadow of the half of it turned to the sun (of its model's,
// in the band where both are drawn, and of its card's), so it looks as far towards the sun
// as its frame reaches (its corner's second uvs' u) and stands in its own shade by
// `impostor_shade` instead.
fn impostor_shadowed(corner: Corner) -> vec3<f32> {
    return corner.world - normalize(view.sun.xyz) * corner.uv2.x;
}

// How much of the sun a far place's pixel takes: less as its normals (`bent`, their mean)
// face apart, since leaves turned every way are not lit as one leaf turned their mean way;
// and, where the sun's maps reach, what its own shade leaves, as its model stands in its own
// shadow. Its paint's third number is how dense it is, half of its shade being in how short
// its normals are: with a normal its material wrote it has none of that, and is twice as dense.
fn impostor_sun(corner: Corner, bent: vec3<f32>) -> f32 {
    let own_shade = impostor_shade(corner, paint.surface.z * select(2.0, 1.0, far_faced));
    return select(1.0, min(length(bent), 1.0), far_faced) * select(1.0, own_shade, sun_mapped(corner.world));
}

// The sky's light on a far place's pixel whose leaves face `n`: some of them, its paint's
// fourth number, are seen from their backs and face the other way. A normal its material
// wrote is the same whichever side is seen.
fn impostor_sky(n: vec3<f32>) -> vec3<f32> {
    return mix(model_sky(n), model_sky(-n), select(0.0, paint.surface.w, far_faced));
}

// Whether the sun casts shadows and one of its maps holds `world`: where `sunlit` looks
// into a map at all, and `lit` takes what it says.
fn sun_mapped(world: vec3<f32>) -> bool {
    if view.shadowed.x <= 0.5 {
        return false;
    }
    if view.cascades[0].tile.z == 0.0 {
        let p = view.shadow * vec4<f32>(world, 1.0);
        return all(abs(p.xy) <= vec2<f32>(1.0)) && p.z >= 0.0 && p.z <= 1.0;
    }
    var inside = false;
    for (var i = 0u; i < 4u; i++) {
        if view.cascades[i].tile.z > 0.0 && held(cascade_at(i, world, vec3<f32>(0.0))) { inside = true; }
    }
    return inside;
}

// How much of the sun gets to a far place's surface past the rest of its model: by how far
// the sun comes to it through the ball its frames fill, the model as dense as the cook
// measured it (`frost_assets`' `far/bake.rs`, `dense` and `through`: the same sum). The
// surface is taken to be half way from the square to the ball's near side.
fn impostor_shade(corner: Corner, dense: f32) -> f32 {
    let at = corner.uv;
    let point = vec3<f32>(at, 0.5 * sqrt(max(1.0 - dot(at, at), 0.0)));
    // The sun in the place's own axes, then in its square's.
    let sun = -normalize(view.sun.xyz);
    let x = normalize(corner.tangent.xyz);
    let y = normalize(corner.normal);
    let own = vec3<f32>(dot(sun, x), dot(sun, y), dot(sun, cross(x, y)));
    let seen = normalize(corner.then);
    let right = impostor_right(seen);
    let way = vec3<f32>(dot(own, right), dot(own, cross(seen, right)), dot(own, seen));
    let along = dot(point, way);
    let long = max(-along + sqrt(max(along * along - dot(point, point) + 1.0, 0.0)), 0.0);
    let thin = 1.0 + dense * long;
    return 1.0 / (thin * thin);
}
