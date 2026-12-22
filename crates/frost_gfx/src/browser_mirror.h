// Reflections on the browser's WebGPU (FROST_MIRROR, the `mirror` feature): the pass
// command that names a flat mirror's target and what `taa` kept (`Command::Reflections`,
// after the stencil and the shelves), bound as group 3 of each pipeline that reads them. A
// game with none binds what it bound before there were any. Included by browser.c after
// browser_paint.h.
#define SET_MIRROR 22

// Binds a flat mirror's target `mirror` and taa's kept picture `kept` (ssr.wgsl) as group 3 of
// `pass` (mirror.wgsl), where a material's own pictures are bound, in their layout, a white
// pixel for either that is not a target: read through the effects' sampler, which is linear
// and held to the edges. Made for the bind and let go of at once, as a material's are.
static void bind_mirror(WGPURenderPassEncoder pass, uint32_t mirror, uint32_t kept) {
    WGPUBindGroupEntry bound[3] = {WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT};
    WGPUTextureView white = picture_view(paint_white);
    bound[0].binding = 0;
    bound[0].textureView = mirror < target_count && targets[mirror].view ? targets[mirror].view : white;
    bound[1].binding = 1;
    bound[1].textureView = kept < target_count && targets[kept].view ? targets[kept].view : white;
    bound[2].binding = 2;
    bound[2].sampler = soft;
    WGPUBindGroupDescriptor d = WGPU_BIND_GROUP_DESCRIPTOR_INIT;
    d.layout = material_layout;
    d.entryCount = 3;
    d.entries = bound;
    WGPUBindGroup group = wgpuDeviceCreateBindGroup(device, &d);
    wgpuTextureViewRelease(white);
    if (!group) return;
    wgpuRenderPassEncoderSetBindGroup(pass, 3, group, 0, NULL);
    wgpuBindGroupRelease(group);
}
