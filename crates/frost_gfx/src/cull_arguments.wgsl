// The CPU supplies index counts and a temporary source-run index in first_instance.
// This pass supplies the GPU survivor count and restores first_instance to zero. A draw
// from other instances than the culled ones (a view model's) says so with all ones there,
// and keeps the count the CPU gave.
@group(0) @binding(0) var<storage, read> counts: array<u32>;
@group(0) @binding(1) var<storage, read_write> args: array<u32>;
@compute @workgroup_size(64)
fn arguments(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = id.x * 5u;
    if at + 4u >= arrayLength(&args) { return; }
    if args[at + 4u] != 0xffffffffu {
        args[at + 1u] = counts[args[at + 4u]];
    }
    args[at + 4u] = 0u;
}
