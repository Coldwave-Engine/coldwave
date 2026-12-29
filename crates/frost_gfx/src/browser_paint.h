// Mesh paint resources, included by browser.c after its shared device helpers.

// Makes what every mesh pipeline shares (each has its own module: its material's
// functions are in it), the first time.
static int open_meshes(void) {
    if (meshes_open) return 1;
    meshes_open = 1;
    open_skin();
    WGPUBindGroupLayoutEntry entries[8] = {WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT, WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT,
                                           WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT, WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT,
                                           WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT, WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT,
                                           WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT, WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT};
    entries[0].binding = 0;
    entries[0].visibility = WGPUShaderStage_Vertex | WGPUShaderStage_Fragment;
    entries[0].buffer.type = WGPUBufferBindingType_Uniform;
    entries[1].binding = 1;
    entries[1].visibility = WGPUShaderStage_Fragment;
    entries[1].texture.sampleType = WGPUTextureSampleType_Depth;
    entries[1].texture.viewDimension = WGPUTextureViewDimension_2D;
    entries[2].binding = 2;
    entries[2].visibility = WGPUShaderStage_Fragment;
    entries[2].sampler.type = WGPUSamplerBindingType_Comparison;
    WGPUBindGroupLayoutDescriptor layout_d = WGPU_BIND_GROUP_LAYOUT_DESCRIPTOR_INIT;
    entries[3] = entries[1];
    entries[3].binding = 3;
    // The ambient occlusion a lit pass reads whole pixels of.
    entries[4].binding = 4;
    entries[4].visibility = WGPUShaderStage_Fragment;
    entries[4].texture.sampleType = WGPUTextureSampleType_Float;
    entries[4].texture.viewDimension = WGPUTextureViewDimension_2D;
    // The frame's floats: the physical sky's data, then the joints skinned meshes are bent
    // by (skin.rs, browser_skin.h).
    entries[5] = floats_entry(6);
    entries[5].visibility = WGPUShaderStage_Vertex | WGPUShaderStage_Fragment;
    // The shadow atlas of the point and spot lights besides the one spot.
    entries[6] = entries[1];
    entries[6].binding = 5;
    // How far ahead each surface is, which ambient occlusion's lit pass and an outline's
    // hull read (occlusion.wgsl, outline.wgsl).
    entries[7] = entries[4];
    entries[7].binding = 8;
    layout_d.entryCount = 8;
    layout_d.entries = entries;
    view_layout = wgpuDeviceCreateBindGroupLayout(device, &layout_d);
#ifdef FROST_BAKED
    open_baked_view(entries);
#endif
    WGPUBindGroupLayoutEntry cast[2] = {entries[0], entries[5]};
    layout_d.entryCount = 2;
    layout_d.entries = cast;
    shadow_layout = wgpuDeviceCreateBindGroupLayout(device, &layout_d);
    WGPUSamplerDescriptor shadow_d = WGPU_SAMPLER_DESCRIPTOR_INIT;
    shadow_d.magFilter = WGPUFilterMode_Linear;
    shadow_d.minFilter = WGPUFilterMode_Linear;
    // Reversed depth: a point as near the sun as the map or nearer is lit.
    shadow_d.compare = WGPUCompareFunction_GreaterEqual;
    shadow_sampler = wgpuDeviceCreateSampler(device, &shadow_d);
    WGPUTextureDescriptor none_d = WGPU_TEXTURE_DESCRIPTOR_INIT;
    none_d.label = text("frost no shadow");
    none_d.size = (WGPUExtent3D){1, 1, 1};
    none_d.format = WGPUTextureFormat_Depth32Float;
    none_d.usage = WGPUTextureUsage_RenderAttachment | WGPUTextureUsage_TextureBinding;
    no_shadow = wgpuDeviceCreateTexture(device, &none_d);
    no_shadow_view = wgpuTextureCreateView(no_shadow, NULL);
    WGPUBindGroupLayoutEntry paints[12];
    for (uint32_t i = 0; i < 11; i++) {
        paints[i] = (WGPUBindGroupLayoutEntry)WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT;
        paints[i].binding = i;
        paints[i].visibility = WGPUShaderStage_Fragment;
        if (i < 4 || i == 6) {
            paints[i].texture.sampleType = WGPUTextureSampleType_Float;
            paints[i].texture.viewDimension = WGPUTextureViewDimension_2D;
        }
    }
    // A tiled ground's grid is read where its corners are placed, and a part's pictures and
    // their sampler where a ground's grass is.
    for (uint32_t i = 0; i < 7; i++) paints[i].visibility = WGPUShaderStage_Vertex | WGPUShaderStage_Fragment;
    paints[4].sampler.type = WGPUSamplerBindingType_Filtering;
    for (uint32_t i = 7; i < 11; i++) paints[i].sampler.type = WGPUSamplerBindingType_Filtering;
    paints[5].buffer.type = WGPUBufferBindingType_Uniform;
    // A skinned mesh's corners' joints.
    paints[11] = floats_entry(11);
    WGPUBindGroupLayoutDescriptor paint_d = WGPU_BIND_GROUP_LAYOUT_DESCRIPTOR_INIT;
    paint_d.entryCount = 12;
    paint_d.entries = paints;
    paint_layout = wgpuDeviceCreateBindGroupLayout(device, &paint_d);
    WGPUSamplerDescriptor sampler_d = WGPU_SAMPLER_DESCRIPTOR_INIT;
    sampler_d.magFilter = WGPUFilterMode_Linear;
    sampler_d.minFilter = WGPUFilterMode_Linear;
    sampler_d.mipmapFilter = WGPUMipmapFilterMode_Linear;
    sampler_d.addressModeU = WGPUAddressMode_Repeat;
    sampler_d.addressModeV = WGPUAddressMode_Repeat;
    paint_sampler = wgpuDeviceCreateSampler(device, &sampler_d);
    const uint8_t white[4] = {255, 255, 255, 255}, flat[4] = {128, 128, 255, 255};
    uint32_t one[5] = {1, 1, 0, 0, 0};
    paint_white = frost_webgpu_image(one, 1, 0, white, 0);
    paint_flat = frost_webgpu_image(one, 1, 0, flat, 0);
    WGPUPipelineLayoutDescriptor pipeline_layout_d = WGPU_PIPELINE_LAYOUT_DESCRIPTOR_INIT;
    // The view, then a part's paint.
    WGPUBindGroupLayout mesh_layouts[3] = {view_layout, paint_layout, image_layout};
    pipeline_layout_d.bindGroupLayoutCount = 3;
    pipeline_layout_d.bindGroupLayouts = mesh_layouts;
    mesh_pipeline_layout = wgpuDeviceCreatePipelineLayout(device, &pipeline_layout_d);
    // A material's own pictures, after the view, the paint and the cookie.
    WGPUBindGroupLayoutEntry owned[3];
    for (uint32_t i = 0; i < 3; i++) {
        owned[i] = (WGPUBindGroupLayoutEntry)WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT;
        owned[i].binding = i;
        owned[i].visibility = WGPUShaderStage_Fragment;
        if (i < 2) {
            owned[i].texture.sampleType = WGPUTextureSampleType_Float;
            owned[i].texture.viewDimension = WGPUTextureViewDimension_2D;
        } else {
            owned[i].sampler.type = WGPUSamplerBindingType_Filtering;
        }
    }
    WGPUBindGroupLayoutDescriptor owned_d = WGPU_BIND_GROUP_LAYOUT_DESCRIPTOR_INIT;
    owned_d.entryCount = 3;
    owned_d.entries = owned;
    material_layout = wgpuDeviceCreateBindGroupLayout(device, &owned_d);
    WGPUBindGroupLayout pictured_layouts[4] = {view_layout, paint_layout, image_layout, material_layout};
    pipeline_layout_d.bindGroupLayoutCount = 4;
    pipeline_layout_d.bindGroupLayouts = pictured_layouts;
    pictured_pipeline_layout = wgpuDeviceCreatePipelineLayout(device, &pipeline_layout_d);
    // An effect's with its own pictures: its targets and numbers, then those as group 1.
    WGPUBindGroupLayout effect_layouts[2] = {effect_layout, material_layout};
    pipeline_layout_d.bindGroupLayoutCount = 2;
    pipeline_layout_d.bindGroupLayouts = effect_layouts;
    effect_pictured_layout = wgpuDeviceCreatePipelineLayout(device, &pipeline_layout_d);
    pipeline_layout_d.bindGroupLayoutCount = 0;
    pipeline_layout_d.bindGroupLayouts = NULL;
    reset_pipeline_layout = wgpuDeviceCreatePipelineLayout(device, &pipeline_layout_d);
    WGPUPipelineLayoutDescriptor sky_layout_d = WGPU_PIPELINE_LAYOUT_DESCRIPTOR_INIT;
    sky_layout_d.bindGroupLayoutCount = 1;
    sky_layout_d.bindGroupLayouts = &view_layout;
    sky_pipeline_layout = wgpuDeviceCreatePipelineLayout(device, &sky_layout_d);
    // The shadow pass's view, then a part's paint (set with each mesh, read by nothing).
    WGPUBindGroupLayout shadow_layouts[2] = {shadow_layout, paint_layout};
    pipeline_layout_d.bindGroupLayoutCount = 2;
    pipeline_layout_d.bindGroupLayouts = shadow_layouts;
    shadow_pipeline_layout = wgpuDeviceCreatePipelineLayout(device, &pipeline_layout_d);
    // The far triangle's (kept.rs): the view alone, since it draws no part.
    pipeline_layout_d.bindGroupLayoutCount = 1;
    far_pipeline_layout = wgpuDeviceCreatePipelineLayout(device, &pipeline_layout_d);
#ifdef FROST_BAKED
    open_baked_pipelines();
#endif
    return 1;
}

// Binds a material's or an effect's own pictures (by number; 0, or one not there, draws as
// white) as group `at` of `pass` (3 for a material's, 1 for an effect's: stage::Owned),
// each read through the paint's sampler, which repeats: made for the bind and let go of at
// once (the pass keeps what it was given).
static void bind_material(WGPURenderPassEncoder pass, const uint32_t *slots, uint32_t at) {
    WGPUBindGroupEntry bound[3];
    WGPUTextureView views[2];
    for (uint32_t i = 0; i < 2; i++) {
        uint32_t at = slots[i] && slots[i] < picture_count && picture_texture(slots[i]) ? slots[i] : paint_white;
        views[i] = picture_view(at);
        bound[i] = (WGPUBindGroupEntry)WGPU_BIND_GROUP_ENTRY_INIT;
        bound[i].binding = i;
        bound[i].textureView = views[i];
    }
    bound[2] = (WGPUBindGroupEntry)WGPU_BIND_GROUP_ENTRY_INIT;
    bound[2].binding = 2;
    bound[2].sampler = paint_sampler;
    WGPUBindGroupDescriptor d = WGPU_BIND_GROUP_DESCRIPTOR_INIT;
    d.layout = material_layout;
    d.entryCount = 3;
    d.entries = bound;
    WGPUBindGroup group = wgpuDeviceCreateBindGroup(device, &d);
    for (uint32_t i = 0; i < 2; i++) wgpuTextureViewRelease(views[i]);
    if (!group) return;
    wgpuRenderPassEncoderSetBindGroup(pass, at, group, 0, NULL);
    wgpuBindGroupRelease(group);
}

// Makes a part's paint: its base colour, normal, surface, glow and occlusion pictures (by
// number; 0 for none, which draws as white, a flat normal, white, white and white), its
// twenty factors, its samplers, and a skinned mesh's corners' joints (`skin_rows` whole
// rows of `skin`; 0 rows for a mesh no joint bends). Returns the bind group's number, or
// UINT32_MAX when it could not be made.
uint32_t frost_webgpu_paint(const uint32_t *pictures_of, const float *factors, const uint32_t *sampling,
                          const void *skin, uint32_t skin_wide, uint32_t skin_rows) {
    if (!open_meshes()) return UINT32_MAX;
    const uint32_t none[5] = {paint_white, paint_flat, paint_white, paint_white, paint_white};
    // The occlusion picture, the fifth given, is binding 6, after the sampler and factors.
    const uint32_t binding[5] = {0, 1, 2, 3, 6};
    WGPUBindGroupEntry bound[12];
    WGPUTextureView views[5];
    for (uint32_t i = 0; i < 5; i++) {
        uint32_t at = pictures_of[i] && pictures_of[i] < picture_count && picture_texture(pictures_of[i]) ? pictures_of[i] : none[i];
        views[i] = picture_view(at);
        bound[i < 4 ? i : 6] = (WGPUBindGroupEntry)WGPU_BIND_GROUP_ENTRY_INIT;
        bound[i < 4 ? i : 6].binding = binding[i];
        bound[i < 4 ? i : 6].textureView = views[i];
    }
    bound[4] = (WGPUBindGroupEntry)WGPU_BIND_GROUP_ENTRY_INIT;
    bound[4].binding = 4;
    WGPUSampler samplers[5];
    for (uint32_t i = 0; i < 5; i++) {
        samplers[i] = paint_sampler;
        if (sampling) {
            const uint32_t *s = sampling + i * 6;
            const WGPUAddressMode wraps[3] = {WGPUAddressMode_Repeat, WGPUAddressMode_MirrorRepeat, WGPUAddressMode_ClampToEdge};
            WGPUSamplerDescriptor sampler = WGPU_SAMPLER_DESCRIPTOR_INIT;
            sampler.addressModeU = wraps[s[0]];
            sampler.addressModeV = wraps[s[1]];
            sampler.magFilter = s[2] ? WGPUFilterMode_Linear : WGPUFilterMode_Nearest;
            sampler.minFilter = s[3] ? WGPUFilterMode_Linear : WGPUFilterMode_Nearest;
            sampler.mipmapFilter = s[4] == 2 ? WGPUMipmapFilterMode_Linear : WGPUMipmapFilterMode_Nearest;
            sampler.lodMaxClamp = s[4] ? 32.0f : 0.0f;
            sampler.maxAnisotropy = s[5];
            samplers[i] = wgpuDeviceCreateSampler(device, &sampler);
        }
        uint32_t binding = i == 0 ? 4 : i + 6;
        bound[binding] = (WGPUBindGroupEntry)WGPU_BIND_GROUP_ENTRY_INIT;
        bound[binding].binding = binding;
        bound[binding].sampler = samplers[i];
    }
    WGPUBufferDescriptor buffer_d = WGPU_BUFFER_DESCRIPTOR_INIT;
    buffer_d.size = 80;
    buffer_d.usage = WGPUBufferUsage_Uniform | WGPUBufferUsage_CopyDst;
    WGPUBuffer numbers = wgpuDeviceCreateBuffer(device, &buffer_d);
    wgpuQueueWriteBuffer(queue, numbers, 0, factors, 80);
    bound[5] = (WGPUBindGroupEntry)WGPU_BIND_GROUP_ENTRY_INIT;
    bound[5].binding = 5;
    bound[5].buffer = numbers;
    bound[5].size = 80;
    WGPUTexture corners = skin_rows ? float_picture(skin_wide, skin_rows, skin) : NULL;
    WGPUTextureView corners_view = corners ? wgpuTextureCreateView(corners, NULL) : NULL;
    bound[11] = (WGPUBindGroupEntry)WGPU_BIND_GROUP_ENTRY_INIT;
    bound[11].binding = 11;
    bound[11].textureView = corners_view ? corners_view : no_skin_view;
    WGPUBindGroupDescriptor d = WGPU_BIND_GROUP_DESCRIPTOR_INIT;
    d.layout = paint_layout;
    d.entryCount = 12;
    d.entries = bound;
    WGPUBindGroup group = wgpuDeviceCreateBindGroup(device, &d);
    // The bind group keeps what it binds alive.
    for (uint32_t i = 0; i < 5; i++) wgpuTextureViewRelease(views[i]);
    if (corners_view) wgpuTextureViewRelease(corners_view);
    if (corners) wgpuTextureRelease(corners);
    wgpuBufferRelease(numbers);
    if (sampling) for (uint32_t i = 0; i < 5; i++) wgpuSamplerRelease(samplers[i]);
    if (!group) return UINT32_MAX;
    return put((void **)&groups, &group_count, &group, sizeof group);
}

// The depth reset before a view model (reset.wgsl): one triangle over the target at the far
// depth, compared with nothing, writing no colour, binding nothing (what the meshes bound
// stays bound for the draws after it), into `into` with `samples`; with `beside`, in a
// distance pass for `taa`, which writes each surface's motion as a second, half-float target.
static void reset_pipeline(WGPUShaderModule module, WGPUTextureFormat into, uint32_t samples, int beside) {
    WGPUColorTargetState none[2] = {WGPU_COLOR_TARGET_STATE_INIT, WGPU_COLOR_TARGET_STATE_INIT};
    none[0].format = into;
    none[1].format = WGPUTextureFormat_RGBA16Float;
    none[0].writeMask = none[1].writeMask = WGPUColorWriteMask_None;
    WGPUFragmentState fragment = WGPU_FRAGMENT_STATE_INIT;
    fragment.module = module;
    fragment.entryPoint = text("reset_fragment");
    fragment.targetCount = beside ? 2 : 1;
    fragment.targets = none;
    WGPUDepthStencilState reset = WGPU_DEPTH_STENCIL_STATE_INIT;
    reset.format = WGPUTextureFormat_Depth32Float;
    reset.depthWriteEnabled = WGPUOptionalBool_True;
    reset.depthCompare = WGPUCompareFunction_Always;
    WGPURenderPipelineDescriptor pipeline_d = WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;
    pipeline_d.label = text("frost depth reset");
    pipeline_d.layout = reset_pipeline_layout;
    pipeline_d.vertex.module = module;
    pipeline_d.vertex.entryPoint = text("reset_vertex");
    pipeline_d.primitive.topology = WGPUPrimitiveTopology_TriangleList;
    pipeline_d.multisample.count = samples;
    pipeline_d.depthStencil = &reset;
    pipeline_d.fragment = &fragment;
    made(&pipeline_d);
}
