
// The screen door a level of detail fades through (`lods.rs` in the renderer): read only by
// `mesh_fragment` in a DITHER module. Each pixel of the frame has a threshold from a 4 by 4
// ordered pattern, (n + 0.5) / 16, on its whole pixel (the same on every backend, and with
// MSAA the whole pixel's samples kept or not together); a door of `door` above 0 keeps the
// pixels below it, one below 0 those at or above its size, so two levels of one thing with
// doors `k` and `-k` cover each pixel once between them. A door of a size over 2 is one of
// that size less 2 whose pixels are strewn by a hash of their place in place of the pattern
// (`GRAIN` in `impostor.rs`): among leaves it is not seen, where rows of dots are.

fn door_threshold(at: vec2<f32>) -> f32 {
    let x = u32(at.x) % 4u;
    let y = u32(at.y) % 4u;
    // The 4 by 4 Bayer matrix, a row at a time.
    var rows = array<u32, 4>(0x0a020800u, 0x060e040cu, 0x09010b03u, 0x050d070fu);
    let n = (rows[y] >> (x * 8u)) & 0xffu;
    return (f32(n) + 0.5) / 16.0;
}

fn door_grain(at: vec2<f32>) -> f32 {
    var n = u32(at.x) * 0x9e3779b1u + u32(at.y) * 0x85ebca77u;
    n = (n ^ (n >> 15u)) * 0xc2b2ae3du;
    n = (n ^ (n >> 13u)) * 0x27d4eb2fu;
    return (f32((n ^ (n >> 16u)) & 0xffu) + 0.5) / 256.0;
}

fn kept(at: vec2<f32>, door: f32) -> bool {
    var threshold = door_threshold(at);
    var share = abs(door);
    if share > 2.0 {
        threshold = door_grain(at);
        share -= 2.0;
    }
    return (threshold < share) == (door > 0.0);
}
