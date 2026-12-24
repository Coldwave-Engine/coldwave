// Owns surface; reads shared View/paint as needed, and the step's clock (`clock()`). No history.
struct Corner {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) own: vec4<f32>,
    @location(5) tangent: vec4<f32>,
    @location(6) @interpolate(flat) look: vec4<f32>,
    @location(7) @interpolate(flat) emission: vec4<f32>,
    // The corner's second uv (a model's TEXCOORD_1, else its first, not moved by the
    // thing's own `Mesh.u` and `Mesh.v`).
    @location(8) uv2: vec2<f32>,
    // Where the corner was in the frame `taa` kept, as its material's `vertex` placed it
    // then (`motion.wgsl`); else where it is.
    @location(9) then: vec3<f32>,
    // Where the drawn thing stands in the world: its placement's own origin; and which way
    // that turns its corners (`handed`).
    @location(10) @interpolate(flat) origin: vec4<f32>,
}

// -1 where the placement whose rows are `a`, `b` and `c` makes a thing its mirror image (an odd
// number of its scales below 0), else 1. A mirror image's triangles turn the other way, so the
// card takes its front for its back; and what a `cross` gives of it points the other way too.
fn handed(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> f32 {
    return select(1.0, -1.0, dot(a, cross(b, c)) < 0.0);
}

// A normal turned by the 3 by 3 part of a placement, whose rows are `a`, `b` and `c`. Where the placement scales every way alike (its columns as long as each other
// and square to each other) that is the matrix times the normal, as it always was, to the
// bit. Where it does not (a ball three times as tall as it is wide) the normal no longer
// stands on the surface that way: it is turned by the inverse transpose, which is the
// matrix of cofactors (each row the cross of the other two) over the determinant, of
// which only the sign matters to a direction (a mirrored thing's normals still point out).
fn turned_normal(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let x = vec3<f32>(a.x, b.x, c.x);
    let y = vec3<f32>(a.y, b.y, c.y);
    let z = vec3<f32>(a.z, b.z, c.z);
    let long = vec3<f32>(dot(x, x), dot(y, y), dot(z, z));
    let lean = abs(vec3<f32>(dot(x, y), dot(y, z), dot(z, x)));
    let most = max(long.x, max(long.y, long.z)) * 0.0001;
    if abs(long.x - long.y) <= most && abs(long.x - long.z) <= most && max(lean.x, max(lean.y, lean.z)) <= most {
        return vec3<f32>(dot(a, n), dot(b, n), dot(c, n));
    }
    let turned = vec3<f32>(dot(cross(b, c), n), dot(cross(c, a), n), dot(cross(a, b), n));
    // One long there, so that it is mixed across a triangle as a unit normal is.
    let out = select(turned, -turned, dot(a, cross(b, c)) < 0.0);
    return out / max(sqrt(dot(out, out)), 1e-30);
}

// The drawn thing's own four numbers, for its material's functions to read.
var<private> thing: vec4<f32>;
// The pixel's second uv, for a material's `fragment` and `light` to read (0 in `vertex`).
var<private> uv2: vec2<f32>;
// Where the drawn thing stands in the world (its placement's own origin), for its
// material's functions to read: with `chance`, what makes one tree unlike the next.
var<private> origin: vec3<f32>;
// In `vertex`: the corner's uv, as its pictures are read: a banner held where its uv says.
var<private> corner_uv: vec2<f32>;
// The corner's colour, its model's times the thing's tint (sRGB: `linear` decodes it), in
// `vertex` and, mixed across the triangle, in `fragment`: a branch that bends by its paint,
// a surface that reads its pictures its own way and still takes its tint.
var<private> corner_color: vec4<f32>;
// In `fragment`: the surface's own normal, one long, before its normal picture bends it.
var<private> face_normal: vec3<f32>;
// What the light reads of the surface, which `fragment` may write: the normal (one long;
// waves, a rock read from three sides), its roughness and its metal. Each is the part's
// own until then.
var<private> lit_normal: vec3<f32>;
var<private> lit_rough: f32;
var<private> lit_metal: f32;
// The pixel drawn, in the frame's pixels (`behind` reads the distance there).
var<private> pixel: vec2<f32>;

// Four numbers from 0 to 1 that belong to the place `at` (a sixteenth of a metre a cell):
// the same wherever and whenever it is asked, on every backend, since it is whole numbers
// hashed (`frost_gfx::chance` is its twin). `chance(origin)` varies a thing by where it
// stands: its hue, its size, when it sways.
fn chance(at: vec3<f32>) -> vec4<f32> {
    let cell = bitcast<vec3<u32>>(vec3<i32>(floor(at * 16.0)));
    var h = (cell.x * 0x9E3779B1u) ^ (cell.y * 0x85EBCA77u + 0x165667B1u) ^ (cell.z * 0xC2B2AE3Du);
    var out: vec4<f32>;
    for (var i = 0; i < 4; i++) {
        h ^= h >> 16u;
        h *= 0x7FEB352Du;
        h ^= h >> 15u;
        h *= 0x846CA68Bu;
        h ^= h >> 16u;
        out[i] = f32(h >> 8u) / 16777216.0;
    }
    return out;
}

// Whether the drawn thing's light is added to what is behind it (`Mesh.blend = "add"`).
var<private> added: bool;

// How a thing is blended, from its look (`MeshDraw::look`): whole (-1), as its model's
// paint says (0), see-through by its alpha (1), added (2) or premultiplied (3). A
// see-through thing that writes depth has 8 more, which only its pipeline reads.
fn blended(look: vec4<f32>) -> f32 {
    return select(look.z, look.z - 8.0, look.z > 7.5);
}

fn numbers() -> array<vec4<f32>, 2> {
    return array<vec4<f32>, 2>(view.materials[MATERIAL * 4u], view.materials[MATERIAL * 4u + 1u]);
}

// A material's next eight numbers (`Material.p8` to `p15`), for its functions to read.
fn more() -> array<vec4<f32>, 2> {
    return array<vec4<f32>, 2>(view.materials[MATERIAL * 4u + 2u], view.materials[MATERIAL * 4u + 3u]);
}

// How many seconds before the step drawn `clock()` reads: 0, but while `mesh_vertex`
// places a corner where it was in the frame `taa` kept (`motion.wgsl`).
var<private> ago: f32;

// The seconds of the step drawn: the step's own, so a frame put back, a seek and a replay
// draw the same picture (`Material` numbers a script writes are the other way to move).
fn clock() -> f32 {
    return view.clock.x - ago;
}

