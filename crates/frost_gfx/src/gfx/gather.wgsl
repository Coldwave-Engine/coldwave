// A stable slot is 128 bytes, copied without converting any floating-point bits.
@group(0) @binding(0) var<storage, read> source: array<u32>;
@group(0) @binding(1) var<storage, read> visible: array<u32>;
@group(0) @binding(2) var<storage, read_write> compact: array<u32>;
@compute @workgroup_size(64)
fn gather(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= arrayLength(&visible) { return; }
    let source_at = visible[id.x] * 32u;
    let to = id.x * 32u;
    for (var word = 0u; word < 32u; word += 1u) {
        compact[to + word] = source[source_at + word];
    }
}
