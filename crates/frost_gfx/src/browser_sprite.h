// A material's sprites (sprite.wgsl): quads drawn through a material's `fragment`, as
// gfx/sprite.rs builds them. Included by browser.c after browser_paint.h, whose layout of a
// material's own pictures a pictured one binds as group 3.

static WGPUPipelineLayout sprite_pictured_layout;

// Builds a material's sprites' pipeline from `module` for one target format: both of the
// quads' buffers, blended as the plain quads are.
static void sprite_pipeline(WGPUShaderModule module, WGPUTextureFormat into, int pictured) {
    WGPUVertexAttribute attributes[7], shape[8];
    WGPUVertexBufferLayout buffers[2];
    quad_buffers(attributes, shape, buffers);
    WGPUColorTargetState target = WGPU_COLOR_TARGET_STATE_INIT;
    target.format = into;
    target.blend = &over_premultiplied;
    target.writeMask = WGPUColorWriteMask_All;
    WGPUFragmentState fragment = WGPU_FRAGMENT_STATE_INIT;
    fragment.module = module;
    fragment.entryPoint = text("sprite_fragment");
    fragment.targetCount = 1;
    fragment.targets = &target;
    WGPURenderPipelineDescriptor pipeline_d = WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;
    pipeline_d.label = text("frost sprite");
    pipeline_d.layout = pictured ? sprite_pictured_layout : pipeline_layout;
    pipeline_d.vertex.module = module;
    pipeline_d.vertex.entryPoint = text("sprite_vertex");
    pipeline_d.vertex.bufferCount = 2;
    pipeline_d.vertex.buffers = buffers;
    pipeline_d.primitive.topology = WGPUPrimitiveTopology_TriangleStrip;
    pipeline_d.fragment = &fragment;
    made(&pipeline_d);
}

// Makes the layout of a material's sprites with its own pictures, the first time one with
// `pictured` is asked for. Returns 0 when it cannot.
static int sprite_layout(int pictured) {
    if (!pictured || sprite_pictured_layout) return 1;
    if (!open_meshes()) return 0;
    WGPUBindGroupLayout layouts[4] = {uniform_layout, backdrop_layout, shelf_layout, material_layout};
    WGPUPipelineLayoutDescriptor d = WGPU_PIPELINE_LAYOUT_DESCRIPTOR_INIT;
    d.bindGroupLayoutCount = 4;
    d.bindGroupLayouts = layouts;
    sprite_pictured_layout = wgpuDeviceCreatePipelineLayout(device, &d);
    return sprite_pictured_layout != NULL;
}
