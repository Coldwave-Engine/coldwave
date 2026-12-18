// Owns vertex; reads shared View/paint as needed. No clock or history.
// Whether the pass bends corners by their joints (`skin.wgsl`): `stage::specialize` sets it.
const SKIN: bool = false;
// Whether the pass draws through a screen door (`screen.wgsl`): `stage::specialize` sets it.
const DITHER: bool = false;
@vertex
fn mesh_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) rest: vec3<f32>,
    @location(1) rest_normal: vec3<f32>,
    @location(2) color: vec4<u32>,
    @location(7) uvs: vec4<f32>,
    @location(9) rest_tangent: vec4<f32>,
    @location(3) row0: vec4<f32>,
    @location(4) row1: vec4<f32>,
    @location(5) row2: vec4<f32>,
    @location(6) tint: vec4<u32>,
    @location(8) own: vec4<f32>,
    @location(10) look: vec4<f32>,
    @location(11) emission: vec4<f32>,
    @location(13) skin: u32,
    @location(15) shift: vec2<f32>,
) -> Corner {
    thing = own;
    // GPU skinning (shaders/skin.wgsl): in a SKIN module, the corner as its joints bend it.
    var position = rest;
    var normal = rest_normal;
    var tangent = rest_tangent;
    if SKIN {
        let skinned = bent(index, skin, rest, rest_normal, rest_tangent);
        position = skinned.position;
        normal = skinned.normal;
        tangent = skinned.tangent;
    }
    let p = vec4<f32>(position, 1.0);
    let placed = vec3<f32>(dot(row0, p), dot(row1, p), dot(row2, p));
    let world = vertex(placed, numbers());
    let turned = turned_normal(row0.xyz, row1.xyz, row2.xyz, normal);
    let along = vec3<f32>(dot(row0.xyz, tangent.xyz), dot(row1.xyz, tangent.xyz), dot(row2.xyz, tangent.xyz));
    let clip = view.clip * vec4<f32>(world, 1.0);
    // Its uv moved by the thing's own (`Mesh.u`, `Mesh.v`): as a model with those uvs is.
    return Corner(clip, world, turned, unorm8(color) * unorm8(tint), uvs.xy + shift, own, vec4<f32>(along, tangent.w), look, emission, uvs.zw);
}

// What clears one square of a shadow map that keeps its others (`kept.rs`): one triangle
// over the viewport, at the far depth a whole map is cleared to (reversed: 0).
@vertex
fn far_vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(index & 2u) * 2.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

// What the shadow pass draws: each corner where the sun's map has it, moved by the
// material's `vertex` as the lit pass moves it.
@vertex
fn shadow_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) rest: vec3<f32>,
    @location(3) row0: vec4<f32>,
    @location(4) row1: vec4<f32>,
    @location(5) row2: vec4<f32>,
    @location(8) own: vec4<f32>,
    @location(13) skin: u32,
) -> @builtin(position) vec4<f32> {
    thing = own;
    // GPU skinning (shaders/skin.wgsl): in a SKIN module, bent as the lit pass bends it.
    var at = rest;
    if SKIN {
        at = bent(index, skin, rest, vec3<f32>(0.0), vec4<f32>(0.0)).position;
    }
    let p = vec4<f32>(at, 1.0);
    let placed = vec3<f32>(dot(row0, p), dot(row1, p), dot(row2, p));
    return view.shadow * vec4<f32>(vertex(placed, numbers()), 1.0);
}

