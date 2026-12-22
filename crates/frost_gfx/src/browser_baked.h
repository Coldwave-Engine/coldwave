// Baked light on the browser's WebGPU (FROST_BAKED, the `baked` feature): the view of a
// game with it, which binds the grid, a 3D texture of half floats the card filters, and its
// sampler as bindings 9 and 10 (baked.wgsl), and the lit, sky and pictured pipelines'
// layouts over it. A game with none binds the view as it was before there was a bake.
// Included by browser.c after the meshes' layouts are declared.
static WGPUBindGroupLayout baked_view_layout;
static WGPUPipelineLayout baked_mesh_pipeline_layout, baked_pictured_pipeline_layout, baked_sky_pipeline_layout;
// The baked light's sampler: linear, held to the grid's edges.
static WGPUSampler baked_sampler;
// The grid `frost_webgpu_baked` handed over, which every view group made after binds.
static WGPUTexture baked_light;

// The view of a game with baked light: the view's eight `entries` and the grid's two.
static void open_baked_view(const WGPUBindGroupLayoutEntry *entries) {
    WGPUBindGroupLayoutEntry baked[10];
    for (uint32_t i = 0; i < 8; i++) baked[i] = entries[i];
    baked[8] = entries[4];
    baked[8].binding = 9;
    baked[8].texture.viewDimension = WGPUTextureViewDimension_3D;
    baked[9] = (WGPUBindGroupLayoutEntry)WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT;
    baked[9].binding = 10;
    baked[9].visibility = WGPUShaderStage_Fragment;
    baked[9].sampler.type = WGPUSamplerBindingType_Filtering;
    WGPUBindGroupLayoutDescriptor layout_d = WGPU_BIND_GROUP_LAYOUT_DESCRIPTOR_INIT;
    layout_d.entryCount = 10;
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

// Hands over the grid for the view groups: `width` by `height` by `depth` texels of four
// half floats, `texels`, copied before returning. Of the size of the one handed over before,
// it is written into that texture, which the groups already made bind too (live light).
// None (`width` 0): the view groups made after bind no grid.
void frost_webgpu_baked(const void *texels, uint32_t width, uint32_t height, uint32_t depth) {
    if (width == 0) {
        if (baked_light) wgpuTextureRelease(baked_light);
        baked_light = NULL;
        return;
    }
    if (!baked_light || wgpuTextureGetWidth(baked_light) != width || wgpuTextureGetHeight(baked_light) != height ||
        wgpuTextureGetDepthOrArrayLayers(baked_light) != depth) {
        if (baked_light) wgpuTextureRelease(baked_light);
        WGPUTextureDescriptor td = WGPU_TEXTURE_DESCRIPTOR_INIT;
        td.size = (WGPUExtent3D){width, height, depth};
        td.dimension = WGPUTextureDimension_3D;
        td.format = WGPUTextureFormat_RGBA16Float;
        // Written by live light on the card too (browser_relight.h).
        td.usage = WGPUTextureUsage_TextureBinding | WGPUTextureUsage_CopyDst | WGPUTextureUsage_StorageBinding;
        baked_light = wgpuDeviceCreateTexture(device, &td);
    }
    WGPUTexelCopyTextureInfo to = WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;
    to.texture = baked_light;
    WGPUTexelCopyBufferLayout layout = WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;
    layout.bytesPerRow = width * 8;
    layout.rowsPerImage = height;
    WGPUExtent3D extent = {width, height, depth};
    wgpuQueueWriteTexture(queue, &to, texels, (size_t)width * height * depth * 8, &layout, &extent);
}

// Writes one slice, at depth `z`, of the grid handed over: `width` by `height` texels of four
// half floats, `texels`, copied before returning (a reflection probe live light traced again).
void frost_webgpu_baked_slice(const void *texels, uint32_t width, uint32_t height, uint32_t z) {
    if (!baked_light || z >= wgpuTextureGetDepthOrArrayLayers(baked_light)) return;
    WGPUTexelCopyTextureInfo to = WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;
    to.texture = baked_light;
    to.origin = (WGPUOrigin3D){0, 0, z};
    WGPUTexelCopyBufferLayout layout = WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;
    layout.bytesPerRow = width * 8;
    layout.rowsPerImage = height;
    WGPUExtent3D extent = {width, height, 1};
    wgpuQueueWriteTexture(queue, &to, texels, (size_t)width * height * 8, &layout, &extent);
}
