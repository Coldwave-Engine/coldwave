
// The screen door a level of detail fades through (`lods.rs` in the renderer): read only by
// `mesh_fragment` in a DITHER module. Each pixel of the frame has a threshold from a 4 by 4
// ordered pattern, (n + 0.5) / 16, on its whole pixel (the same on every backend, and with
// MSAA the whole pixel's samples kept or not together); a door of `door` above 0 keeps the
// pixels below it, one below 0 those at or above its size, so two levels of one thing with
// doors `k` and `-k` cover each pixel once between them.

fn door_threshold(at: vec2<f32>) -> f32 {
    let x = u32(at.x) % 4u;
    let y = u32(at.y) % 4u;
    // The 4 by 4 Bayer matrix, a row at a time.
    var rows = array<u32, 4>(0x0a020800u, 0x060e040cu, 0x09010b03u, 0x050d070fu);
    let n = (rows[y] >> (x * 8u)) & 0xffu;
    return (f32(n) + 0.5) / 16.0;
}

fn kept(at: vec2<f32>, door: f32) -> bool {
    let threshold = door_threshold(at);
    if door > 0.0 {
        return threshold < door;
    }
    return threshold >= -door;
}
