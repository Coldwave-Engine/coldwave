// Baked light on the browser's WebGPU (FROST_BAKED, the `baked` feature): the view of a
// game with it, which binds the grid, a 3D texture of half floats the card filters, and its
// sampler as bindings 9 and 10 (baked.wgsl), and the lit, sky and pictured pipelines'
// layouts over it. A game with none binds the view as it was before there was a bake.
// Included by browser.c after the meshes' layouts are declared.
static WGPUBindGroupLayout baked_view_layout;
static WGPUPipelineLayout baked_mesh_pipeline_layout, baked_pictured_pipeline_layout, baked_sky_pipeline_layout;
// The baked light's sampler: linear, held to the grid's edges.
static WGPUSampler baked_sampler;
// The grid `frost_webgpu_baked` handed over for the next view group, which takes it.
static WGPUTexture baked_light;

// The view of a game with baked light: the view's nine `entries` and the grid's two.
static void open_baked_view(const WGPUBindGroupLayoutEntry *entries) {
    WGPUBindGroupLayoutEntry baked[11];
    for (uint32_t i = 0; i < 9; i++) baked[i] = entries[i];
    baked[9] = entries[7];
    baked[9].binding = 9;
    baked[9].texture.sampleType = WGPUTextureSampleType_Float;
    baked[9].texture.viewDimension = WGPUTextureViewDimension_3D;
    baked[10] = (WGPUBindGroupLayoutEntry)WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT;
    baked[10].binding = 10;
    baked[10].visibility = WGPUShaderStage_Fragment;
    baked[10].sampler.type = WGPUSamplerBindingType_Filtering;
    WGPUBindGroupLayoutDescriptor layout_d = WGPU_BIND_GROUP_LAYOUT_DESCRIPTOR_INIT;
    layout_d.entryCount = 11;
    layout_d.entries = baked;
    baked_view_layout = wgpuDeviceCreateBindGroupLayout(device, &layout_d);
    WGPUSamplerDescriptor sd = WGPU_SAMPLER_DESCRIPTOR_INIT;
    sd.magFilter = WGPUFilterMode_Linear;
    sd.minFilter = WGPUFilterMode_Linear;
    baked_sampler = wgpuDeviceCreateSampler(device, &sd);
}

// The lit meshes', the pictured ones' and the sky's layouts over that view.
static void open_baked_pipelines(void) {
    WGPUBindGroupLayout layouts[4] = {baked_view_layout, paint_layout, image_layout, material_layout};
    WGPUPipelineLayoutDescriptor d = WGPU_PIPELINE_LAYOUT_DESCRIPTOR_INIT;
    d.bindGroupLayouts = layouts;
    d.bindGroupLayoutCount = 3;
    baked_mesh_pipeline_layout = wgpuDeviceCreatePipelineLayout(device, &d);
    d.bindGroupLayoutCount = 4;
    baked_pictured_pipeline_layout = wgpuDeviceCreatePipelineLayout(device, &d);
    d.bindGroupLayoutCount = 1;
    baked_sky_pipeline_layout = wgpuDeviceCreatePipelineLayout(device, &d);
}

// Hands over the grid for the next view group: `width` by `height` by `depth` texels of
// four half floats, `texels`, copied before returning.
void frost_webgpu_baked(const void *texels, uint32_t width, uint32_t height, uint32_t depth) {
    if (baked_light) wgpuTextureRelease(baked_light);
    WGPUTextureDescriptor td = WGPU_TEXTURE_DESCRIPTOR_INIT;
    td.size = (WGPUExtent3D){width, height, depth};
    td.dimension = WGPUTextureDimension_3D;
    td.format = WGPUTextureFormat_RGBA16Float;
    td.usage = WGPUTextureUsage_TextureBinding | WGPUTextureUsage_CopyDst;
    baked_light = wgpuDeviceCreateTexture(device, &td);
    WGPUTexelCopyTextureInfo to = WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;
    to.texture = baked_light;
    WGPUTexelCopyBufferLayout layout = WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;
    layout.bytesPerRow = width * 8;
    layout.rowsPerImage = height;
    WGPUExtent3D extent = {width, height, depth};
    wgpuQueueWriteTexture(queue, &to, texels, (size_t)width * height * depth * 8, &layout, &extent);
}
