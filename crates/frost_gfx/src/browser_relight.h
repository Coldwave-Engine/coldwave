// Live light on the card in the browser's WebGPU (FROST_BAKED; relight.wgsl, relight.rs,
// gfx/relight.rs is wgpu's twin): the scene's words, the grid the card keeps, and each job's
// steps traced and settled into the grid's texture (`baked_light`), its commands handed to
// the device at once, before the frame's passes that read it. Rust lays out every word.
// Included by browser.c after browser_baked.h.
static WGPUBindGroupLayout relight_layout;
static WGPUComputePipeline relight_trace, relight_settle;
static WGPUBuffer relight_scene, relight_frame, relight_steps, relight_traced, relight_grid;
static uint64_t relight_frame_size, relight_steps_size, relight_traced_size;

// Makes the pipelines of `source` (relight.wgsl) once: 1 when the device has what they need.
uint32_t frost_webgpu_relight_open(const char *source, size_t length) {
    if (relight_trace) return 1;
    WGPULimits limits = WGPU_LIMITS_INIT;
    if (wgpuDeviceGetLimits(device, &limits) != WGPUStatus_Success) return 0;
    if (limits.maxStorageBuffersPerShaderStage < 5 || limits.maxStorageTexturesPerShaderStage < 1 ||
        limits.maxComputeWorkgroupSizeX < 256 || limits.maxComputeInvocationsPerWorkgroup < 256) return 0;
    WGPUBindGroupLayoutEntry e[6];
    for (uint32_t i = 0; i < 6; i++) {
        e[i] = (WGPUBindGroupLayoutEntry)WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT;
        e[i].binding = i;
        e[i].visibility = WGPUShaderStage_Compute;
        if (i < 5) e[i].buffer.type = i < 3 ? WGPUBufferBindingType_ReadOnlyStorage : WGPUBufferBindingType_Storage;
    }
    e[5].storageTexture.access = WGPUStorageTextureAccess_WriteOnly;
    e[5].storageTexture.format = WGPUTextureFormat_RGBA16Float;
    e[5].storageTexture.viewDimension = WGPUTextureViewDimension_3D;
    WGPUBindGroupLayoutDescriptor ld = WGPU_BIND_GROUP_LAYOUT_DESCRIPTOR_INIT;
    ld.entryCount = 6;
    ld.entries = e;
    relight_layout = wgpuDeviceCreateBindGroupLayout(device, &ld);
    WGPUPipelineLayoutDescriptor pd = WGPU_PIPELINE_LAYOUT_DESCRIPTOR_INIT;
    pd.bindGroupLayoutCount = 1;
    pd.bindGroupLayouts = &relight_layout;
    WGPUPipelineLayout layout = wgpuDeviceCreatePipelineLayout(device, &pd);
    WGPUShaderModule module = compile(source, length, "relight");
    WGPUComputePipelineDescriptor d = WGPU_COMPUTE_PIPELINE_DESCRIPTOR_INIT;
    d.layout = layout;
    d.compute.module = module;
    d.label = text("relight.trace");
    d.compute.entryPoint = text("trace");
    relight_trace = wgpuDeviceCreateComputePipeline(device, &d);
    d.label = text("relight.settle");
    d.compute.entryPoint = text("settle");
    relight_settle = wgpuDeviceCreateComputePipeline(device, &d);
    wgpuShaderModuleRelease(module);
    wgpuPipelineLayoutRelease(layout);
    return relight_trace && relight_settle;
}

// A storage buffer of `bytes` (at least 16) holding `data`, in place of `*buffer`.
static void relight_put(WGPUBuffer *buffer, const void *data, size_t bytes) {
    if (*buffer) wgpuBufferRelease(*buffer);
    WGPUBufferDescriptor d = WGPU_BUFFER_DESCRIPTOR_INIT;
    d.label = text("frost relight");
    d.size = bytes < 16 ? 16 : (bytes + 3) / 4 * 4;
    d.usage = WGPUBufferUsage_Storage | WGPUBufferUsage_CopyDst;
    *buffer = wgpuDeviceCreateBuffer(device, &d);
    if (bytes) wgpuQueueWriteBuffer(queue, *buffer, 0, data, bytes);
}

// The scene's words, in place of those before.
void frost_webgpu_relight_scene(const void *words, size_t bytes) { relight_put(&relight_scene, words, bytes); }

// The grid as the card starts it, twenty floats a probe (the bake's).
void frost_webgpu_relight_grid(const void *floats, size_t bytes) { relight_put(&relight_grid, floats, bytes); }

// A buffer at least `bytes` long in `*buffer` (`*size` long now), written with `data`.
static void relight_grow(WGPUBuffer *buffer, uint64_t *size, const void *data, size_t bytes, uint64_t least) {
    uint64_t want = bytes > least ? bytes : least;
    if (!*buffer || *size < want) {
        *size = want * 2 < 256 ? 256 : want * 2;
        if (*buffer) wgpuBufferRelease(*buffer);
        WGPUBufferDescriptor d = WGPU_BUFFER_DESCRIPTOR_INIT;
        d.label = text("frost relight");
        d.size = *size;
        d.usage = WGPUBufferUsage_Storage | WGPUBufferUsage_CopyDst;
        *buffer = wgpuDeviceCreateBuffer(device, &d);
    }
    if (bytes) wgpuQueueWriteBuffer(queue, *buffer, 0, data, bytes);
}

// One job: the frame's words, then its steps laid one after another in `steps`, each at the
// offset, of the size and with the probes `at` gives (three numbers a step); traced and
// settled in order, and handed to the device. 0 when nothing was set up to run it.
uint32_t frost_webgpu_relight(const void *frame, size_t frame_bytes, const void *steps, size_t steps_bytes,
                              const uint32_t *at, uint32_t count) {
    if (!relight_trace || !relight_scene || !relight_grid || !baked_light) return 0;
    uint32_t most = 0;
    for (uint32_t s = 0; s < count; s++) most = at[3 * s + 2] > most ? at[3 * s + 2] : most;
    relight_grow(&relight_frame, &relight_frame_size, frame, frame_bytes, 16);
    relight_grow(&relight_steps, &relight_steps_size, steps, steps_bytes, 16);
    relight_grow(&relight_traced, &relight_traced_size, NULL, 0, (uint64_t)most * 80 + 16);
    WGPUTextureViewDescriptor vd = WGPU_TEXTURE_VIEW_DESCRIPTOR_INIT;
    vd.dimension = WGPUTextureViewDimension_3D;
    WGPUTextureView view = wgpuTextureCreateView(baked_light, &vd);
    WGPUCommandEncoder commands = wgpuDeviceCreateCommandEncoder(device, NULL);
    WGPUComputePassDescriptor pd = WGPU_COMPUTE_PASS_DESCRIPTOR_INIT;
    pd.label = text("relight");
    WGPUComputePassEncoder pass = wgpuCommandEncoderBeginComputePass(commands, &pd);
    for (uint32_t s = 0; s < count; s++) {
        WGPUBindGroupEntry e[6];
        for (uint32_t i = 0; i < 6; i++) {
            e[i] = (WGPUBindGroupEntry)WGPU_BIND_GROUP_ENTRY_INIT;
            e[i].binding = i;
        }
        e[0].buffer = relight_scene; e[0].size = wgpuBufferGetSize(relight_scene);
        e[1].buffer = relight_frame; e[1].size = relight_frame_size;
        e[2].buffer = relight_steps; e[2].offset = at[3 * s]; e[2].size = at[3 * s + 1];
        e[3].buffer = relight_grid; e[3].size = wgpuBufferGetSize(relight_grid);
        e[4].buffer = relight_traced; e[4].size = relight_traced_size;
        e[5].textureView = view;
        WGPUBindGroupDescriptor gd = WGPU_BIND_GROUP_DESCRIPTOR_INIT;
        gd.layout = relight_layout;
        gd.entryCount = 6;
        gd.entries = e;
        WGPUBindGroup group = wgpuDeviceCreateBindGroup(device, &gd);
        wgpuComputePassEncoderSetBindGroup(pass, 0, group, 0, NULL);
        if (at[3 * s + 2]) {
            wgpuComputePassEncoderSetPipeline(pass, relight_trace);
            wgpuComputePassEncoderDispatchWorkgroups(pass, at[3 * s + 2], 1, 1);
        }
        wgpuComputePassEncoderSetPipeline(pass, relight_settle);
        wgpuComputePassEncoderDispatchWorkgroups(pass, 1, 1, 1);
        wgpuBindGroupRelease(group);
    }
    wgpuComputePassEncoderEnd(pass);
    wgpuComputePassEncoderRelease(pass);
    WGPUCommandBuffer done = wgpuCommandEncoderFinish(commands, NULL);
    wgpuQueueSubmit(queue, 1, &done);
    wgpuCommandBufferRelease(done);
    wgpuCommandEncoderRelease(commands);
    wgpuTextureViewRelease(view);
    return 1;
}
