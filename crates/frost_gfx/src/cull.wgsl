// A workgroup owns a run. Scan each 64-instance block in order; no atomic append
// may reorder coplanar surfaces or alpha. Each run keeps its original base offset.
@group(0) @binding(0) var<storage, read> plan: array<u32>;
@group(0) @binding(1) var<storage, read> source: array<u32>;
@group(0) @binding(2) var<storage, read_write> destination: array<u32>;
@group(0) @binding(3) var<storage, read_write> counts: array<u32>;
var<workgroup> run_count: u32;
var<workgroup> prefix: array<u32, 64>;

fn visible(at: u32) -> bool {
    let b = plan[25] + at * 5u;
    let ball = vec4<f32>(bitcast<f32>(plan[b+1u]), bitcast<f32>(plan[b+2u]),
                         bitcast<f32>(plan[b+3u]), bitcast<f32>(plan[b+4u]));
    if ball.w < 0.0 { return true; }
    for (var i = 0u; i < 6u; i++) {
        let p = i * 4u;
        let plane = vec4<f32>(bitcast<f32>(plan[p]), bitcast<f32>(plan[p+1u]),
                              bitcast<f32>(plan[p+2u]), bitcast<f32>(plan[p+3u]));
        let distance = plane.x*ball.x + plane.y*ball.y + plane.z*ball.z + plane.w;
        let error = 1e-5 * (abs(ball.x) + abs(ball.y) + abs(ball.z) + abs(plane.w) + ball.w + 1.0);
        if distance < -ball.w - error { return false; }
    }
    return true;
}

@compute @workgroup_size(64)
fn cull(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let run = group.x;
    let first = plan[26u + run*2u];
    if lane == 0u { run_count = plan[27u + run*2u]; }
    // Storage reads are not uniform in WGSL. Broadcast the loop bound explicitly so
    // browsers can prove every lane reaches every scan barrier.
    let count = workgroupUniformLoad(&run_count);
    var written = 0u;
    for (var base = 0u; base < count; base += 64u) {
        let at = base + lane;
        var keep = 0u;
        if at < count {
            keep = select(0u, 1u, visible(first + at));
        }
        prefix[lane] = keep;
        workgroupBarrier();
        for (var stride = 1u; stride < 64u; stride *= 2u) {
            var before = 0u;
            if lane >= stride { before = prefix[lane - stride]; }
            workgroupBarrier();
            prefix[lane] += before;
            workgroupBarrier();
        }
        if keep != 0u {
            let slot = plan[plan[25] + (first + at)*5u];
            let out = first + written + prefix[lane] - 1u;
            for (var word = 0u; word < 32u; word++) {
                destination[out*32u + word] = source[slot*32u + word];
            }
        }
        written += prefix[63];
        workgroupBarrier();
    }
    if lane == 0u { counts[first] = written; }
}
