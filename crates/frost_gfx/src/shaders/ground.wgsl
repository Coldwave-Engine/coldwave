// Owns ground; reads shared View/paint as needed. No clock or history.
// A ground tile's corner by its `index` in the tile, in the ground's own frame, and its uv
// (the ground's own x and z, which its layers are tiled over): `tile` is the tile's first
// corner's column and row on the whole ground, the columns between two of its corners, and
// the ground's last column (a corner past it is put on it), the paint's `grid` the distance
// between two corners and the ground's half size: the sums the one mesh's corners were made by.
// A coarser level's corners after the tile's are its skirt's, each edge's in turn (its first
// row, last column, last row, first column), under the edge's own (their height says how far).
struct GroundCorner {
    at: vec3<f32>,
    uv: vec2<f32>,
}

fn ground_corner(index: u32, height: f32, tile: vec4<f32>) -> GroundCorner {
    let step = u32(tile.z);
    // A tile's own levels have a corner every 1, 2 or 4 columns of its 64; a wider square
    // (2 by 2 tiles and up) as many corners as a tile's coarsest, further apart.
    let width = 64u / min(step, 4u) + 1u;
    let last = u32(tile.w);
    var i = index % width;
    var j = index / width;
    if index >= width * width {
        let along = (index - width * width) % width;
        let edge = (index - width * width) / width;
        i = select(select(select(0u, along, edge == 2u), width - 1u, edge == 1u), along, edge == 0u);
        j = select(select(select(along, width - 1u, edge == 2u), along, edge == 1u), 0u, edge == 0u);
    }
    let column = min(u32(tile.x) + i * step, last);
    let row = min(u32(tile.y) + j * step, last);
    let along = f32(column) * paint.grid.x - paint.grid.z;
    let down = f32(row) * paint.grid.y - paint.grid.w;
    return GroundCorner(vec3<f32>(along, height, down), vec2<f32>(along, down));
}

// A normal kept as its x and z over the sum of its three numbers' sizes (a ground's never
// points down), one long again.
fn unfolded(folded: vec2<f32>) -> vec3<f32> {
    return normalize(vec3<f32>(folded.x, 1.0 - abs(folded.x) - abs(folded.y), folded.y));
}

// A ground tile's corners, lit: as `mesh_vertex`, from a height and a folded normal, white,
// with no tangent.
@vertex
fn ground_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) height: f32,
    @location(1) folded: vec2<f32>,
    @location(3) row0: vec4<f32>,
    @location(4) row1: vec4<f32>,
    @location(5) row2: vec4<f32>,
    @location(6) tint: vec4<u32>,
    @location(8) own: vec4<f32>,
    @location(11) emission: vec4<f32>,
    @location(12) tile: vec4<f32>,
) -> Corner {
    thing = own;
    origin = vec3<f32>(row0.w, row1.w, row2.w);
    let corner = ground_corner(index, height, tile);
    let normal = unfolded(folded);
    let p = vec4<f32>(corner.at, 1.0);
    let placed = vec3<f32>(dot(row0, p), dot(row1, p), dot(row2, p));
    let world = vertex(placed, numbers());
    let turned = turned_normal(row0.xyz, row1.xyz, row2.xyz, normal);
    let clip = view.clip * vec4<f32>(world, 1.0);
    return Corner(clip, world, turned, unorm8(tint), corner.uv, own, vec4<f32>(0.0), vec4<f32>(-1.0, -1.0, 0.0, 1.0), vec4<f32>(emission.xyz, 0.0), corner.uv, world, vec4<f32>(origin, 1.0));
}

// A ground tile's corners where the sun's map has them.
@vertex
fn ground_shadow_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) height: f32,
    @location(3) row0: vec4<f32>,
    @location(4) row1: vec4<f32>,
    @location(5) row2: vec4<f32>,
    @location(8) own: vec4<f32>,
    @location(12) tile: vec4<f32>,
) -> @builtin(position) vec4<f32> {
    thing = own;
    origin = vec3<f32>(row0.w, row1.w, row2.w);
    let p = vec4<f32>(ground_corner(index, height, tile).at, 1.0);
    let placed = vec3<f32>(dot(row0, p), dot(row1, p), dot(row2, p));
    return view.shadow * vec4<f32>(vertex(placed, numbers()), 1.0);
}

