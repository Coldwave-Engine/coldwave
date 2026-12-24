// A model's picture the page's browser has read (`frost.pictures`, web/index.html): put on a
// texture of its own from there, and its smaller levels made on the card (halve.wgsl).

#include <emscripten/em_js.h>

// Whether the page has read the file `name`, `w` by `h` pixels.
EM_JS(int, page_has, (const char *name, uint32_t w, uint32_t h), {
    var page = Module["page"] || globalThis["frost"];
    var read = page && page["pictures"] && page["pictures"][UTF8ToString(name)];
    return read && read["width"] === w && read["height"] === h ? 1 : 0;
});

// Puts it on level 0 of `texture` and lets it go: the card has it now.
EM_JS(void, page_put, (const char *name, WGPUQueue to, WGPUTexture texture), {
    var pictures = (Module["page"] || globalThis["frost"])["pictures"], named = UTF8ToString(name);
    var read = pictures[named];
    delete pictures[named];
    WebGPU.getJsObject(to)["copyExternalImageToTexture"](
        {"source": read}, {"texture": WebGPU.getJsObject(texture)}, [read["width"], read["height"]]);
    read["close"]();
});
EM_JS_DEPS(frost_page, "$WebGPU,$UTF8ToString");

// The pipelines that make a level from the one above it: 0 a colour's, 1 any other's.
static WGPURenderPipeline halving[2];

static WGPURenderPipeline halve_pipeline(const char *wgsl, size_t wgsl_len, int colour) {
    if (halving[!colour]) return halving[!colour];
    WGPUShaderModule module = compile(wgsl, wgsl_len, "frost halve");
    WGPUColorTargetState target = WGPU_COLOR_TARGET_STATE_INIT;
    target.format = texel_kinds[0].format;
    WGPUFragmentState fragment = WGPU_FRAGMENT_STATE_INIT;
    fragment.module = module;
    fragment.entryPoint = text(colour ? "colour" : "plain");
    fragment.targetCount = 1;
    fragment.targets = &target;
    WGPURenderPipelineDescriptor d = WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;
    d.label = text("frost halve");
    d.vertex.module = module;
    d.vertex.entryPoint = text("corner");
    d.fragment = &fragment;
    halving[!colour] = wgpuDeviceCreateRenderPipeline(device, &d);
    wgpuShaderModuleRelease(module);
    return halving[!colour];
}

// One level of `texture` seen alone.
static WGPUTextureView level_view(WGPUTexture texture, uint32_t level) {
    WGPUTextureViewDescriptor d = WGPU_TEXTURE_VIEW_DESCRIPTOR_INIT;
    d.dimension = WGPUTextureViewDimension_2D;
    d.arrayLayerCount = 1;
    d.baseMipLevel = level;
    d.mipLevelCount = 1;
    return wgpuTextureCreateView(texture, &d);
}

// The picture the page has read from the file `name`, for meshes, `of[0]` by `of[1]` pixels
// with `levels` levels: like frost_webgpu_image, whose number and `of` it gives. 0 when the
// page has none of that size.
uint32_t frost_webgpu_page_image(const char *name, uint32_t *of, uint32_t levels, int colour, const char *wgsl, size_t wgsl_len) {
    if (!page_has(name, of[0], of[1])) return 0;
    uint32_t slot = picture_slot();
    if (!slot) return 0;
    const uint32_t key[KEY_WORDS] = {of[0], of[1], 0, levels, 1};
    Picture made = {0};
    made.shelf = shelf_layer(key, 0, WGPUTextureUsage_RenderAttachment, &made.layer);
    if (!made.shelf) return 0;
    WGPUTexture texture = shelves[made.shelf - 1].texture;
    page_put(name, queue, texture);
    WGPURenderPipeline pipeline = halve_pipeline(wgsl, wgsl_len, colour);
    WGPUBindGroupLayout layout = wgpuRenderPipelineGetBindGroupLayout(pipeline, 0);
    WGPUCommandEncoder halves = wgpuDeviceCreateCommandEncoder(device, NULL);
    for (uint32_t at = 1; at < levels; at++) {
        WGPUTextureView above = level_view(texture, at - 1), into = level_view(texture, at);
        WGPUBindGroup group = bound_picture(layout, above, NULL);
        WGPURenderPassColorAttachment on = WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;
        on.view = into;
        on.loadOp = WGPULoadOp_Clear;
        on.storeOp = WGPUStoreOp_Store;
        WGPURenderPassDescriptor pass_d = WGPU_RENDER_PASS_DESCRIPTOR_INIT;
        pass_d.colorAttachmentCount = 1;
        pass_d.colorAttachments = &on;
        WGPURenderPassEncoder pass = wgpuCommandEncoderBeginRenderPass(halves, &pass_d);
        wgpuRenderPassEncoderSetPipeline(pass, pipeline);
        wgpuRenderPassEncoderSetBindGroup(pass, 0, group, 0, NULL);
        wgpuRenderPassEncoderDraw(pass, 3, 1, 0, 0);
        wgpuRenderPassEncoderEnd(pass);
        wgpuRenderPassEncoderRelease(pass);
        wgpuBindGroupRelease(group);
        wgpuTextureViewRelease(above);
        wgpuTextureViewRelease(into);
    }
    WGPUCommandBuffer done = wgpuCommandEncoderFinish(halves, NULL);
    wgpuQueueSubmit(queue, 1, &done);
    wgpuCommandBufferRelease(done);
    wgpuCommandEncoderRelease(halves);
    wgpuBindGroupLayoutRelease(layout);
    pictures[slot] = made;
    of[3] = made.layer;
    of[4] = made.shelf;
    return slot;
}
