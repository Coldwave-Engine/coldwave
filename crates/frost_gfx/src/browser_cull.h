// The same stable workgroup scan and argument kernel as native wgpu, supplied by Rust.
static WGPUComputePipeline cull_pipeline, cull_arguments;
static WGPUBuffer cull_plan, cull_counts;
static uint64_t cull_plan_capacity, cull_counts_capacity, cull_cursor;
static uint32_t cull_target = UINT32_MAX, cull_count;
static WGPULimits cull_limits;

static WGPUComputePipeline compute_pipeline(const char *source, size_t length, const char *entry) {
    WGPUShaderModule module = compile(source, length, entry);
    WGPUComputePipelineDescriptor d = WGPU_COMPUTE_PIPELINE_DESCRIPTOR_INIT;
    d.label = text(entry);
    d.compute.module = module;
    d.compute.entryPoint = text(entry);
    WGPUComputePipeline pipeline = wgpuDeviceCreateComputePipeline(device, &d);
    wgpuShaderModuleRelease(module);
    return pipeline;
}
uint32_t frost_webgpu_cull_open(const char *source, size_t length, const char *args, size_t args_length) {
    if (cull_pipeline) return 1;
    cull_limits = (WGPULimits)WGPU_LIMITS_INIT;
    if (wgpuDeviceGetLimits(device, &cull_limits) != WGPUStatus_Success) return 0;
    if (cull_limits.maxStorageBuffersPerShaderStage < 4 || cull_limits.maxComputeWorkgroupSizeX < 64) return 0;
    cull_pipeline = compute_pipeline(source, length, "cull");
    cull_arguments = compute_pipeline(args, args_length, "arguments");
    return cull_pipeline && cull_arguments;
}
static void cull_grow(WGPUBuffer *buffer, uint64_t *capacity, uint64_t bytes) {
    if (*capacity >= bytes) return;
    if (*buffer) wgpuBufferRelease(*buffer);
    *capacity = bytes < 4096 ? 4096 : bytes * 2;
    WGPUBufferDescriptor d = WGPU_BUFFER_DESCRIPTOR_INIT;
    d.label = text("frost culling");
    d.size = *capacity;
    d.usage = WGPUBufferUsage_Storage | WGPUBufferUsage_CopyDst;
    *buffer = wgpuDeviceCreateBuffer(device, &d);
}
static void compute_dispatch(WGPUComputePipeline pipeline, WGPUBindGroupEntry *entries, uint32_t count, uint32_t groups) {
    WGPUBindGroupLayout layout = wgpuComputePipelineGetBindGroupLayout(pipeline, 0);
    WGPUBindGroupDescriptor d = WGPU_BIND_GROUP_DESCRIPTOR_INIT;
    d.layout = layout;
    d.entryCount = count;
    d.entries = entries;
    WGPUBindGroup group = wgpuDeviceCreateBindGroup(device, &d);
    if (!encoder) encoder = wgpuDeviceCreateCommandEncoder(device, NULL);
    WGPUComputePassEncoder pass = wgpuCommandEncoderBeginComputePass(encoder, NULL);
    wgpuComputePassEncoderSetPipeline(pass, pipeline);
    wgpuComputePassEncoderSetBindGroup(pass, 0, group, 0, NULL);
    wgpuComputePassEncoderDispatchWorkgroups(pass, groups, 1, 1);
    wgpuComputePassEncoderEnd(pass);
    wgpuComputePassEncoderRelease(pass);
    wgpuBindGroupRelease(group);
    wgpuBindGroupLayoutRelease(layout);
}
uint32_t frost_webgpu_cull(uint32_t from, uint32_t to, const void *bytes, size_t size, uint32_t runs, uint32_t count) {
    cull_target = UINT32_MAX;
    if (!cull_pipeline || !runs || !count || runs > cull_limits.maxComputeWorkgroupsPerDimension ||
        size > cull_limits.maxStorageBufferBindingSize ||
        wgpuBufferGetSize(buffers[from]) > cull_limits.maxStorageBufferBindingSize ||
        wgpuBufferGetSize(buffers[to]) > cull_limits.maxStorageBufferBindingSize) return 0;
    uint64_t align = cull_limits.minStorageBufferOffsetAlignment;
    uint64_t offset = (cull_cursor + align - 1) / align * align;
    cull_grow(&cull_plan, &cull_plan_capacity, offset + size);
    cull_grow(&cull_counts, &cull_counts_capacity, (uint64_t)count * 4);
    wgpuQueueWriteBuffer(queue, cull_plan, offset, bytes, size);
    WGPUBindGroupEntry e[4] = {WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT,
                              WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT};
    for (uint32_t i = 0; i < 4; i++) e[i].binding = i;
    e[0].buffer = cull_plan; e[0].offset = offset; e[0].size = size;
    e[1].buffer = buffers[from]; e[1].size = wgpuBufferGetSize(buffers[from]);
    e[2].buffer = buffers[to]; e[2].size = wgpuBufferGetSize(buffers[to]);
    e[3].buffer = cull_counts; e[3].size = (uint64_t)count * 4;
    compute_dispatch(cull_pipeline, e, 4, runs);
    cull_target = to;
    cull_cursor = offset + size;
    cull_count = count;
    return 1;
}
void frost_webgpu_cull_clear(void) { cull_target = UINT32_MAX; }
static void count_indirect(WGPUBuffer buffer, uint64_t offset, uint64_t bytes) {
    WGPUBindGroupEntry e[2] = {WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT};
    e[0].buffer = cull_counts; e[0].size = (uint64_t)cull_count * 4;
    e[1].binding = 1; e[1].buffer = buffer; e[1].offset = offset; e[1].size = bytes;
    compute_dispatch(cull_arguments, e, 2, (uint32_t)((bytes / 20 + 63) / 64));
}
