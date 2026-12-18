// One invocation owns one changed persistent slot. All words are copied verbatim;
// unchanged slots are never read or written. Inputs contain no repeated slot.
@group(0) @binding(0) var<storage, read> updates: array<u32>;
@group(0) @binding(1) var<storage, read_write> instances: array<u32>;
@compute @workgroup_size(64)
fn scatter(@builtin(global_invocation_id) id: vec3<u32>) {
    let count = updates[0];
    if id.x >= count { return; }
    let to = updates[1u + id.x] * 32u;
    let read_at = 1u + count + id.x * 32u;
    for (var word = 0u; word < 32u; word += 1u) {
        instances[to + word] = updates[read_at + word];
    }
}
