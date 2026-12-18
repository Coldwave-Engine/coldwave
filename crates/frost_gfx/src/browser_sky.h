// The sky: its float data's upload and its pipeline. Included after the shared device,
// resource tables and the meshes' layouts.
uint32_t frost_webgpu_view(uint32_t buffer, uint32_t shadow, uint32_t spot, uint32_t shade, uint32_t ahead, uint32_t joints, uint32_t atlas, const void *pixels, uint32_t width, uint32_t height) {
    if (buffer >= buffer_count || !view_layout) return UINT32_MAX;
#ifdef FROST_BAKED
    WGPUBindGroupEntry bound[11] = {WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT,
                                  WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT,
                                  WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT,
                                  WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT};
#else
    WGPUBindGroupEntry bound[9] = {WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT,
                                 WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT,
                                 WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT};
#endif
    WGPUTextureView white = picture_view(paint_white);
    bound[0].binding = 0;
    bound[0].buffer = buffers[buffer];
    bound[1].binding = 1;
    bound[1].textureView = shadow < target_count && targets[shadow].view ? targets[shadow].view : no_shadow_view;
    bound[2].binding = 2;
    bound[2].sampler = shadow_sampler;
    bound[3].binding = 3;
    bound[3].textureView = spot < target_count && targets[spot].view ? targets[spot].view : no_shadow_view;
    bound[4].binding = 4;
    bound[4].textureView = shade < target_count && targets[shade].view ? targets[shade].view : white;
    WGPUTextureDescriptor td = WGPU_TEXTURE_DESCRIPTOR_INIT;
    td.size = (WGPUExtent3D){width, height, 1};
    td.format = WGPUTextureFormat_RGBA32Float;
    td.usage = WGPUTextureUsage_TextureBinding | WGPUTextureUsage_CopyDst;
    WGPUTexture texture = wgpuDeviceCreateTexture(device, &td);
    WGPUTexelCopyTextureInfo to = WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;
    to.texture = texture;
    WGPUTexelCopyBufferLayout layout = WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;
    layout.bytesPerRow = width * 16;
    WGPUExtent3D extent = {width, height, 1};
    wgpuQueueWriteTexture(queue, &to, pixels, (size_t)width * height * 16, &layout, &extent);
    WGPUTextureView view = wgpuTextureCreateView(texture, NULL);
    bound[5].binding = 6;
    bound[5].textureView = joints_view(joints);
    bound[6].binding = 5;
    bound[6].textureView = atlas < target_count && targets[atlas].view ? targets[atlas].view : no_shadow_view;
    bound[7].binding = 7;
    bound[7].textureView = view;
    // How far ahead each surface is, which an outline's hull reads (outline.wgsl).
    bound[8].binding = 8;
    bound[8].textureView = ahead < target_count && targets[ahead].view ? targets[ahead].view : white;
    WGPUBindGroupDescriptor d = WGPU_BIND_GROUP_DESCRIPTOR_INIT;
    d.layout = view_layout;
    d.entryCount = 9;
#ifdef FROST_BAKED
    // A game with baked light's (`frost_webgpu_baked` handed its grid over just before).
    WGPUTexture light = baked_light;
    WGPUTextureView light_view = light ? wgpuTextureCreateView(light, NULL) : NULL;
    baked_light = NULL;
    if (light) {
        bound[9].binding = 9;
        bound[9].textureView = light_view;
        bound[10].binding = 10;
        bound[10].sampler = baked_sampler;
        d.layout = baked_view_layout;
        d.entryCount = 11;
    }
#endif
    d.entries = bound;
    WGPUBindGroup group = wgpuDeviceCreateBindGroup(device, &d);
#ifdef FROST_BAKED
    if (light) {
        wgpuTextureViewRelease(light_view);
        wgpuTextureRelease(light);
    }
#endif
    wgpuTextureViewRelease(view);
    wgpuTextureViewRelease(white);
    wgpuTextureRelease(texture);
    return put((void **)&groups, &group_count, &group, sizeof group);
}

// Builds the sky's pipeline for one target format: one triangle over the target, bound to
// the view (sky.wgsl).
static void sky_pipeline(WGPUShaderModule module, WGPUTextureFormat into, uint32_t samples) {
    WGPUColorTargetState target = WGPU_COLOR_TARGET_STATE_INIT;
    target.format = into;
    target.writeMask = WGPUColorWriteMask_All;
    WGPUFragmentState fragment = WGPU_FRAGMENT_STATE_INIT;
    fragment.module = module;
    fragment.entryPoint = text("sky_fragment");
    fragment.targetCount = 1;
    fragment.targets = &target;
    WGPURenderPipelineDescriptor pipeline_d = WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;
    pipeline_d.label = text("frost sky");
    pipeline_d.layout = sky_pipeline_layout;
#ifdef FROST_BAKED
    if (sky_baked) pipeline_d.layout = baked_sky_pipeline_layout;
#endif
    pipeline_d.multisample.count = samples;
    pipeline_d.vertex.module = module;
    pipeline_d.vertex.entryPoint = text("sky_vertex");
    pipeline_d.primitive.topology = WGPUPrimitiveTopology_TriangleList;
    pipeline_d.fragment = &fragment;
    made(&pipeline_d);
}

// Asks for the sky's pipeline from `wgsl` (sky.wgsl) as frost_webgpu_mesh_pipeline does a
// mesh's. Returns its number, or UINT32_MAX when the browser refused its module.
uint32_t frost_webgpu_sky_pipeline(const char *wgsl, size_t wgsl_len, int half, uint32_t samples) {
    if (!open_meshes()) return UINT32_MAX;
    WGPUShaderModule module = compile(wgsl, wgsl_len, "frost sky");
    if (!module) return UINT32_MAX;
#ifdef FROST_BAKED
    // `half`'s second bit: over the view of a game with baked light.
    uint32_t made = ask((Recipe){.kind = SKY, .half = half & 1, .pictured = half >> 1, .samples = samples, .module = module});
#else
    uint32_t made = ask((Recipe){.kind = SKY, .half = half, .samples = samples, .module = module});
#endif
    wgpuShaderModuleRelease(module);
    return made;
}
