// A mask's stencil (`Mask`, `masks.rs`) and the pixel-perfect world's entry points
// (`pixel.wgsl`): each only in a program with the feature (FROST_MASKS, FROST_PIXEL, from
// build.rs); without it each of these does nothing, and the compiler leaves it out.

// A quads' pipeline's stencil: `stencil` 1 tests it, equal to the reference (how many
// masks deep), and keeps it; 2 cuts a mask in, adding one where the stencil is the
// reference and the mask's picture has half its alpha or more (`mask_fragment`, which
// writes no colour); 3 takes it out again, subtracting one where it is the reference. 0:
// no stencil. With `shapes` 2, the pixel pipeline's twin.
static void mask_state(int shapes, int stencil, WGPURenderPipelineDescriptor *pipeline,
                       WGPUDepthStencilState *state, WGPUColorTargetState *target, WGPUFragmentState *fragment) {
    *state = (WGPUDepthStencilState)WGPU_DEPTH_STENCIL_STATE_INIT;
#ifdef FROST_MASKS
    if (!stencil) return;
    state->format = WGPUTextureFormat_Depth24PlusStencil8;
    state->depthWriteEnabled = WGPUOptionalBool_False;
    state->depthCompare = WGPUCompareFunction_Always;
    WGPUStencilFaceState face = WGPU_STENCIL_FACE_STATE_INIT;
    face.compare = WGPUCompareFunction_Equal;
    face.failOp = WGPUStencilOperation_Keep;
    face.depthFailOp = WGPUStencilOperation_Keep;
    face.passOp = stencil == 2 ? WGPUStencilOperation_IncrementClamp
                : stencil == 3 ? WGPUStencilOperation_DecrementClamp
                               : WGPUStencilOperation_Keep;
    state->stencilFront = face;
    state->stencilBack = face;
    state->stencilReadMask = 0xff;
    state->stencilWriteMask = 0xff;
    pipeline->depthStencil = state;
    if (stencil >= 2) {
        target->writeMask = WGPUColorWriteMask_None;
        // A pixel-perfect game's cut, at the frame's pixels (pixel_mask.wgsl).
        fragment->entryPoint = text(shapes == 2 ? "pixel_mask_fragment" : "mask_fragment");
    }
#else
    (void)shapes, (void)stencil, (void)pipeline, (void)target, (void)fragment;
#endif
}

// A target of kind 3, a mask's stencil: only drawn into.
static void mask_target(WGPUTextureDescriptor *d, int kind) {
#ifdef FROST_MASKS
    if (kind == 3) {
        d->format = WGPUTextureFormat_Depth24PlusStencil8;
        d->usage = WGPUTextureUsage_RenderAttachment;
    }
#else
    (void)d, (void)kind;
#endif
}

// A pass's depth target that is a mask's stencil starts at 0 and is not kept.
static void mask_pass(WGPURenderPassDepthStencilAttachment *tested, WGPUTexture texture) {
#ifdef FROST_MASKS
    if (wgpuTextureGetFormat(texture) == WGPUTextureFormat_Depth24PlusStencil8) {
        tested->depthLoadOp = WGPULoadOp_Clear;
        tested->depthStoreOp = tested->stencilStoreOp = WGPUStoreOp_Discard;
        tested->stencilLoadOp = WGPULoadOp_Clear;
    }
#else
    (void)tested, (void)texture;
#endif
}

// The pixel-perfect world's quads (`shapes` 2) are drawn by pixel.wgsl's functions.
static void pixel_entries(int shapes, WGPUFragmentState *fragment, WGPUVertexState *vertex) {
#ifdef FROST_PIXEL
    if (shapes == 2) {
        fragment->entryPoint = text("pixel_fragment");
        vertex->entryPoint = text("pixel_vertex");
    }
#else
    (void)shapes, (void)fragment, (void)vertex;
#endif
}
