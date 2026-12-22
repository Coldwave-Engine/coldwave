// The quads' vertex buffers, which the plain quads' and shapes' pipelines (browser.c) and a
// material's sprites' (browser_sprite.h) read. Included by browser.c.

// The quads' two buffers, as gfx.rs's QUAD_BUFFERS: an instance, and beside it its entry of
// the shapes' buffer (batch.rs's pack_shapes), a shape's or a material's (sprite.wgsl).
static void quad_buffers(WGPUVertexAttribute attributes[7], WGPUVertexAttribute shape[8], WGPUVertexBufferLayout buffers[2]) {
    // One instance: centre, size, rotation, colour, image part, how much it is added, and
    // its picture's layer (at location 14, past the shapes'). The same layout as gfx.rs.
    const WGPUVertexFormat formats[7] = {WGPUVertexFormat_Float32x2, WGPUVertexFormat_Float32x2,
                                         WGPUVertexFormat_Float32,   WGPUVertexFormat_Uint8x4,
                                         WGPUVertexFormat_Float32x4, WGPUVertexFormat_Float32,
                                         WGPUVertexFormat_Uint32};
    const uint64_t offsets[7] = {0, 8, 16, 20, 24, 40, 44};
    for (uint32_t i = 0; i < 7; i++) {
        attributes[i] = (WGPUVertexAttribute)WGPU_VERTEX_ATTRIBUTE_INIT;
        attributes[i].format = formats[i];
        attributes[i].offset = offsets[i];
        attributes[i].shaderLocation = i < 6 ? i : 14;
    }
    buffers[0] = (WGPUVertexBufferLayout)WGPU_VERTEX_BUFFER_LAYOUT_INIT;
    buffers[1] = (WGPUVertexBufferLayout)WGPU_VERTEX_BUFFER_LAYOUT_INIT;
    buffers[0].stepMode = WGPUVertexStepMode_Instance;
    buffers[0].arrayStride = INSTANCE_BYTES;
    buffers[0].attributeCount = 7;
    buffers[0].attributes = attributes;
    // A shape's own numbers, as gfx.rs reads them: kind, width, from, to; dash, two more
    // and a clip's radius; corners; three colours; the clip; a box's fill beyond them.
    const WGPUVertexFormat shaped[8] = {WGPUVertexFormat_Float32x4, WGPUVertexFormat_Float32x4,
                                        WGPUVertexFormat_Float32x4, WGPUVertexFormat_Uint8x4,
                                        WGPUVertexFormat_Uint8x4,   WGPUVertexFormat_Uint8x4,
                                        WGPUVertexFormat_Float32x4, WGPUVertexFormat_Float32x4};
    const uint64_t places[8] = {0, 16, 32, 48, 52, 56, 60, 76};
    for (uint32_t i = 0; i < 8; i++) {
        shape[i] = WGPU_VERTEX_ATTRIBUTE_INIT;
        shape[i].format = shaped[i];
        shape[i].offset = places[i];
        shape[i].shaderLocation = 6 + i;
    }
    buffers[1].stepMode = WGPUVertexStepMode_Instance;
    buffers[1].arrayStride = SHAPE_BYTES;
    buffers[1].attributeCount = 8;
    buffers[1].attributes = shape;
}
