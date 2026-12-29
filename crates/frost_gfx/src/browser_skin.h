// Skinning on the device (skin.rs, shaders/skin.wgsl), included by browser.c before the
// mesh paint: pictures of 32-bit floats the shaders read whole, rows of SKIN_ROW texels.
// A skinned mesh's corners' joints are its paint's binding 11; the frame's picture, the
// physical sky's data in its first rows and then the joints, three texels a joint, is a
// target the frame graph writes, bound with the view.

#define SKIN_ROW 1024u

// What a mesh no joint bends binds for its corners, and a view with no joints picture: one
// texel, never read.
static WGPUTexture no_skin;
static WGPUTextureView no_skin_view;

// A picture of `rows` rows of `wide` 32-bit float texels, filled with `bytes` (whole rows) when
// it is not NULL.
static WGPUTexture float_picture(uint32_t wide, uint32_t rows, const void *bytes) {
    WGPUTextureDescriptor d = WGPU_TEXTURE_DESCRIPTOR_INIT;
    d.label = text("frost skin");
    d.size = (WGPUExtent3D){wide, rows, 1};
    d.format = WGPUTextureFormat_RGBA32Float;
    d.usage = WGPUTextureUsage_TextureBinding | WGPUTextureUsage_CopyDst;
    WGPUTexture texture = wgpuDeviceCreateTexture(device, &d);
    if (bytes && texture) {
        WGPUTexelCopyTextureInfo to = WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;
        to.texture = texture;
        WGPUTexelCopyBufferLayout layout = WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;
        layout.bytesPerRow = wide * 16;
        layout.rowsPerImage = rows;
        WGPUExtent3D size = {wide, rows, 1};
        wgpuQueueWriteTexture(queue, &to, bytes, (size_t)wide * 16 * rows, &layout, &size);
    }
    return texture;
}

// Makes the frame's joints picture of `rows` rows, kept as a target. Returns its number.
uint32_t frost_webgpu_joints(uint32_t rows) {
    Target target;
    target.texture = float_picture(SKIN_ROW, rows, NULL);
    target.view = wgpuTextureCreateView(target.texture, NULL);
    return put((void **)&targets, &target_count, &target, sizeof target);
}

// Writes `size` bytes, whole rows, into the frame's picture `joints` from row `first`.
void frost_webgpu_write_joints(uint32_t joints, uint32_t first, const void *bytes, size_t size) {
    if (joints >= target_count || !targets[joints].texture) return;
    uint32_t rows = (uint32_t)(size / (SKIN_ROW * 16));
    uint32_t most = wgpuTextureGetHeight(targets[joints].texture);
    if (first >= most) return;
    if (rows > most - first) rows = most - first;
    if (!rows) return;
    WGPUTexelCopyTextureInfo to = WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;
    to.texture = targets[joints].texture;
    to.origin.y = first;
    WGPUTexelCopyBufferLayout layout = WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;
    layout.bytesPerRow = SKIN_ROW * 16;
    layout.rowsPerImage = rows;
    WGPUExtent3D extent = {SKIN_ROW, rows, 1};
    wgpuQueueWriteTexture(queue, &to, bytes, (size_t)SKIN_ROW * 16 * rows, &layout, &extent);
}

// The view of the joints picture `joints`, or the texel never read.
static WGPUTextureView joints_view(uint32_t joints) {
    return joints < target_count && targets[joints].view ? targets[joints].view : no_skin_view;
}

// A layout entry for a picture of floats the vertex stage reads whole.
static WGPUBindGroupLayoutEntry floats_entry(uint32_t binding) {
    WGPUBindGroupLayoutEntry entry = WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT;
    entry.binding = binding;
    entry.visibility = WGPUShaderStage_Vertex;
    entry.texture.sampleType = WGPUTextureSampleType_UnfilterableFloat;
    entry.texture.viewDimension = WGPUTextureViewDimension_2D;
    return entry;
}

// Makes the texel never read, the first time a mesh pipeline is opened.
static void open_skin(void) {
    WGPUTextureDescriptor d = WGPU_TEXTURE_DESCRIPTOR_INIT;
    d.label = text("frost no skin");
    d.size = (WGPUExtent3D){1, 1, 1};
    d.format = WGPUTextureFormat_RGBA32Float;
    d.usage = WGPUTextureUsage_TextureBinding;
    no_skin = wgpuDeviceCreateTexture(device, &d);
    no_skin_view = wgpuTextureCreateView(no_skin, NULL);
}
