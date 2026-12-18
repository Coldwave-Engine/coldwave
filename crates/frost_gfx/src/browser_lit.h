// 2D lights (`lit.wgsl`, `lit2d.rs`): the quads' group 0 with the lights' block beside the
// camera, and the lit quads' entry points, as gfx/lit.rs makes them for wgpu. Included
// only in a program with the feature (FROST_LIGHTS2D, from build.rs), so a program without
// it is compiled from the same text as before.

// The lights' block: 32 lights of four rows of four whole numbers (lit2d::BLOCK_BYTES).
#define LIGHTS_BYTES 2048
static WGPUBuffer lights_block;
#ifdef FROST_SHADOWS2D
// The shadowed lights' maps (lit2d/shadows.rs): 16 rows of 512 32-bit float texels, in a
// program with 2D shadows (FROST_SHADOWS2D) alone.
#define SHADOW_BINS 512
#define SHADOW_ROWS 16
#define LIT_BINDINGS 3
static WGPUTexture shadow_maps;
static WGPUTextureView shadow_maps_view;
#else
#define LIT_BINDINGS 2
#endif

// The quads' group 0: the camera for the vertex stage, the lights' block for the fragments.
static WGPUBindGroupLayout lit_uniform_layout(WGPUBindGroupLayoutEntry *entry, WGPUBindGroupLayoutDescriptor *d) {
    WGPUBindGroupLayoutEntry entries[3] = {*entry, *entry, WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT};
    entries[1].binding = 1;
    entries[1].visibility = WGPUShaderStage_Fragment;
    d->entryCount = LIT_BINDINGS;
    d->entries = entries;
    WGPUBufferDescriptor block = WGPU_BUFFER_DESCRIPTOR_INIT;
    block.size = LIGHTS_BYTES;
    block.usage = WGPUBufferUsage_Uniform | WGPUBufferUsage_CopyDst;
    lights_block = wgpuDeviceCreateBuffer(device, &block);
#ifdef FROST_SHADOWS2D
    entries[2].binding = 2;
    entries[2].visibility = WGPUShaderStage_Fragment;
    entries[2].texture.sampleType = WGPUTextureSampleType_UnfilterableFloat;
    entries[2].texture.viewDimension = WGPUTextureViewDimension_2D;
    WGPUTextureDescriptor maps = WGPU_TEXTURE_DESCRIPTOR_INIT;
    maps.label = text("frost shadows2d");
    maps.size = (WGPUExtent3D){SHADOW_BINS, SHADOW_ROWS, 1};
    maps.format = WGPUTextureFormat_R32Float;
    maps.usage = WGPUTextureUsage_TextureBinding | WGPUTextureUsage_CopyDst;
    shadow_maps = wgpuDeviceCreateTexture(device, &maps);
    shadow_maps_view = wgpuTextureCreateView(shadow_maps, NULL);
#endif
    return wgpuDeviceCreateBindGroupLayout(device, d);
}

// A quads' group 0 for the camera `bound` (binding 0), with the lights' block beside it.
static WGPUBindGroup lit_uniforms(WGPUBindGroupDescriptor *d, WGPUBindGroupEntry *bound) {
    WGPUBindGroupEntry both[3] = {*bound, WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT};
    both[1].binding = 1;
    both[1].buffer = lights_block;
    both[1].size = LIGHTS_BYTES;
#ifdef FROST_SHADOWS2D
    both[2].binding = 2;
    both[2].textureView = shadow_maps_view;
#endif
    d->entryCount = LIT_BINDINGS;
    d->entries = both;
    return wgpuDeviceCreateBindGroup(device, d);
}

// The lit quads (`shapes` 4) and their pixel-perfect twin (5): their entry points, and the
// word after an instance's picture part read as the whole number it is (the lights).
static void lit_entries(int shapes, WGPUFragmentState *fragment, WGPUVertexState *vertex,
                        WGPUVertexAttribute *attributes) {
    if (shapes == 4 || shapes == 5) {
        vertex->entryPoint = text("lit_vertex");
#ifdef FROST_NORMALS2D
        // With normal maps (normals2d.wgsl): the fragments that read them.
        fragment->entryPoint = text("lit_normal_fragment");
#else
        fragment->entryPoint = text("lit_fragment");
#endif
        attributes[5].format = WGPUVertexFormat_Uint32;
    }
#ifdef FROST_PIXEL
    // The pixel-perfect twin, only in a program that draws pixel-perfect.
    if (shapes == 5) {
        vertex->entryPoint = text("lit_pixel_vertex");
#ifdef FROST_NORMALS2D
        fragment->entryPoint = text("lit_pixel_normal_fragment");
#else
        fragment->entryPoint = text("lit_pixel_fragment");
#endif
    }
#endif
}

// Writes the frame's lights' block (`lit2d::block`), and the shadow maps' rows after it.
void frost_webgpu_lights(const void *bytes, size_t size) {
    if (!lights_block || !size) return;
    wgpuQueueWriteBuffer(queue, lights_block, 0, bytes, size < LIGHTS_BYTES ? size : LIGHTS_BYTES);
#ifdef FROST_SHADOWS2D
    size_t row = SHADOW_BINS * 4;
    size_t rows = size > LIGHTS_BYTES ? (size - LIGHTS_BYTES) / row : 0;
    if (rows > SHADOW_ROWS) rows = SHADOW_ROWS;
    if (!rows) return;
    WGPUTexelCopyTextureInfo to = WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;
    to.texture = shadow_maps;
    WGPUTexelCopyBufferLayout layout = WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;
    layout.bytesPerRow = (uint32_t)row;
    layout.rowsPerImage = (uint32_t)rows;
    WGPUExtent3D extent = {SHADOW_BINS, (uint32_t)rows, 1};
    wgpuQueueWriteTexture(queue, &to, (const char *)bytes + LIGHTS_BYTES, row * rows, &layout, &extent);
#endif
}
