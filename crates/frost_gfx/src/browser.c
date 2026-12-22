// The browser's own WebGPU, through Emscripten's <webgpu/webgpu.h> (the emdawnwebgpu
// port): the second backend's side of the seam the frame graph runs on (run.rs). It
// makes buffers, bind groups, targets, pipelines and pictures, and draws a pass from a
// list of commands into the page's canvas or into one of the graph's targets; everything
// about passes and quads is above it, in Rust, written once for both backends.
// browser.rs calls these functions.
//
// Every pipeline that may draw 8-bit colour is built twice, once for the canvas's format
// and once for an 8-bit target, and a pass picks by where it draws, as gfx.rs does for a
// window. Each is built beside the page when a frame first draws with it, or before
// (browser_later.h).
//
// It is C, not Rust declarations of the same functions, so that the compiler checks
// every structure and enumeration against the header the port ships. The header changes
// between port versions, and a Rust copy of its layouts would go wrong without a word.
//
// What it draws must stay what gfx.rs draws: the same shader text, the same instance
// layout, the same blending. The picture test in frost_cli compares the two.
//
// The page asks the browser for a device before the program starts and passes it in as
// Module.preinitializedWebGPUDevice, so nothing here has to wait for one.

#include <stdlib.h>
#include <string.h>
#include <webgpu/webgpu.h>

// Bytes per quad in the instance buffer; batch.rs packs them.
#define INSTANCE_BYTES 48
// Bytes per quad in the shapes' buffer; batch.rs packs them.
#define SHAPE_BYTES 92
// A pass drawn into the canvas, not a target.
#define CANVAS UINT32_MAX
// A pass with no colour, into its depth target alone: the sun's shadow map.
#define NOTHING (UINT32_MAX - 1)

static WGPUDevice device;
static WGPUQueue queue;
static WGPUSurface surface;
static WGPUTextureFormat format;
static WGPUShaderModule shader;
static WGPUBindGroupLayout uniform_layout;
// The quads' pipeline layout, and their twin's that mixes shelves (browser_shelf.h).
static WGPUPipelineLayout pipeline_layout, mixing_pipeline_layout;
// What an effect reads is bound through, and their sampler. Each effect has its own
// module: its function, then what every effect is run with (effect.wgsl).
static WGPUBindGroupLayout effect_layout;
static WGPUPipelineLayout effect_pipeline_layout;
static WGPUPipelineLayout effect_pictured_layout;  // with its own pictures (browser_paint.h)
static WGPUSampler soft;
// What the meshes' view is bound through, made with the first mesh pipeline (each
// pipeline compiles its own module, with its material's functions).
static int meshes_open;
// A part's paint is bound through this: four pictures, their sampler, their factors and
// the occlusion picture.
static WGPUBindGroupLayout paint_layout;
static WGPUSampler paint_sampler;
// What a part has not: white (a base colour, a surface, a glow: each its factors alone)
// and a flat normal (pictures' numbers).
static uint32_t paint_white, paint_flat;
static WGPUBindGroupLayout view_layout;
static WGPUPipelineLayout mesh_pipeline_layout;
// A material's own pictures (`[render.materials] NAME.pictures`): two pictures and their
// sampler, group 3 of the pipelines of a material that names any.
static WGPUBindGroupLayout material_layout;
static WGPUPipelineLayout pictured_pipeline_layout;
// The sky's: the view alone. The depth reset's before a view model: none (browser_paint.h).
static WGPUPipelineLayout sky_pipeline_layout, reset_pipeline_layout;
// The shadow pass's view (the uniform buffer alone) and pipeline layout; how the sun's
// map is read (compared, smooth, held at its edges); and the map bound when no shadows
// are cast, one pixel never read.
static WGPUBindGroupLayout shadow_layout;
static WGPUPipelineLayout shadow_pipeline_layout, far_pipeline_layout;
static WGPUSampler shadow_sampler;
static WGPUTexture no_shadow;
static WGPUTextureView no_shadow_view;

// What the frame graph made, each by its number: buffers, bind groups, targets and
// pipelines (each for the canvas, and for a target; one of the two may be NULL). A freed
// slot is NULL and may be given out again.
static WGPUBuffer *buffers;
static uint32_t buffer_count;
static WGPUBindGroup *groups;
static uint32_t group_count;
typedef struct {
    WGPUTexture texture;
    WGPUTextureView view;
} Target;
static Target *targets;
static uint32_t target_count;
#include "browser_later.h"

// The frame being drawn: the canvas's texture, its view and the commands recorded since
// the last submit.
static WGPUTexture frame_texture;
static WGPUTextureView frame_view;
static WGPUCommandEncoder encoder;

// A picture on the device: its shelf's number (browser_shelf.h; 0 in an empty slot) and its
// layer on it. Slot 0 is one white pixel, which a quad with no image samples.
typedef struct {
    uint32_t shelf, layer;
} Picture;
static Picture *pictures;
static uint32_t picture_count;
static WGPUBindGroupLayout image_layout;

static WGPUStringView text(const char *s) {
    return (WGPUStringView){s, WGPU_STRLEN};
}

#include "browser_mask.h"
#ifdef FROST_LIGHTS2D
#include "browser_lit.h"
#endif

// Puts `item` (`size` bytes) in the first slot of a table whose first pointer is NULL, or
// in a new slot at its end. Returns its number, or UINT32_MAX when there is no memory.
static uint32_t put(void **table, uint32_t *count, const void *item, size_t size) {
    char *slots = *table;
    for (uint32_t i = 0; i < *count; i++) {
        if (!*(void **)(slots + i * size)) {
            memcpy(slots + i * size, item, size);
            return i;
        }
    }
    char *grown = realloc(*table, (*count + 1) * size);
    if (!grown) return UINT32_MAX;
    memcpy(grown + *count * size, item, size);
    *table = grown;
    return (*count)++;
}

// What a picture's texels are, in the order `Texels` has in `texels.rs`: RGBA bytes, or
// blocks of 4 by 4 of sixteen bytes, and what a device must have for each.
static const struct {
    WGPUTextureFormat format;
    WGPUFeatureName needs;
} texel_kinds[4] = {
    {WGPUTextureFormat_RGBA8Unorm, 0},
    {WGPUTextureFormat_ASTC4x4Unorm, WGPUFeatureName_TextureCompressionASTC},
    {WGPUTextureFormat_BC7RGBAUnorm, WGPUFeatureName_TextureCompressionBC},
    {WGPUTextureFormat_ETC2RGBA8Unorm, WGPUFeatureName_TextureCompressionETC2},
};

// Whether the device reads pictures in blocks of the kind `texels` (1 to 3).
int frost_webgpu_has_texels(int texels) {
    return wgpuDeviceHasFeature(device, texel_kinds[texels].needs);
}

#include "browser_shelf.h"

// Sets the canvas's drawing size in pixels. Frames are shown with the browser's vsync.
void frost_webgpu_resize(uint32_t width, uint32_t height) {
    WGPUSurfaceConfiguration config = WGPU_SURFACE_CONFIGURATION_INIT;
    config.device = device;
    config.format = format;
    config.usage = WGPUTextureUsage_RenderAttachment;
    config.width = width;
    config.height = height;
    config.alphaMode = WGPUCompositeAlphaMode_Opaque;
    config.presentMode = WGPUPresentMode_Fifo;
    wgpuSurfaceConfigure(surface, &config);
}

// A module made, by its text's length and two hashes of it (FNV-1a from two starts).
typedef struct {
    size_t len;
    uint64_t hash[2];
    WGPUShaderModule module;
} Compiled;
static Compiled *compiled;
static size_t compiled_count;

// The module of `wgsl`, the caller's to release: the one made for the same text before, or
// a new one, kept. Many pipelines are one text with other settings (which faces, by
// coverage, into which format), and the browser parsed it again for each.
static WGPUShaderModule compile(const char *wgsl, size_t wgsl_len, const char *label) {
    uint64_t hash[2] = {0xcbf29ce484222325ull, 0x84222325cbf29ce4ull};
    for (size_t i = 0; i < wgsl_len; i++) {
        hash[0] = (hash[0] ^ (uint8_t)wgsl[i]) * 0x100000001b3ull;
        hash[1] = (hash[1] ^ (uint8_t)wgsl[i]) * 0x100000001b3ull;
    }
    for (size_t i = 0; i < compiled_count; i++) {
        if (compiled[i].len == wgsl_len && compiled[i].hash[0] == hash[0] && compiled[i].hash[1] == hash[1]) {
            wgpuShaderModuleAddRef(compiled[i].module);
            return compiled[i].module;
        }
    }
    WGPUShaderSourceWGSL source = WGPU_SHADER_SOURCE_WGSL_INIT;
    source.code = (WGPUStringView){wgsl, wgsl_len};
    WGPUShaderModuleDescriptor shader_d = WGPU_SHADER_MODULE_DESCRIPTOR_INIT;
    shader_d.nextInChain = &source.chain;
    shader_d.label = text(label);
    WGPUShaderModule module = wgpuDeviceCreateShaderModule(device, &shader_d);
    Compiled *grown = module ? realloc(compiled, (compiled_count + 1) * sizeof(Compiled)) : NULL;
    if (grown) {
        compiled = grown;
        compiled[compiled_count++] = (Compiled){wgsl_len, {hash[0], hash[1]}, module};
        wgpuShaderModuleAddRef(module);
    }
    return module;
}

// Makes what every effect pipeline shares: the layout of two targets read, a sampler, a
// uniform block and a third target read (what `taa` kept), and the sampler.
static void open_effects(void) {
    WGPUBindGroupLayoutEntry entries[5] = {WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT, WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT,
                                           WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT, WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT,
                                           WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT};
    for (uint32_t i = 0; i < 5; i++) {
        entries[i].binding = i;
        entries[i].visibility = WGPUShaderStage_Fragment;
        if (i == 2 || i == 3) continue;
        entries[i].texture.sampleType = WGPUTextureSampleType_Float;
        entries[i].texture.viewDimension = WGPUTextureViewDimension_2D;
    }
    entries[2].sampler.type = WGPUSamplerBindingType_Filtering;
    entries[3].buffer.type = WGPUBufferBindingType_Uniform;
    WGPUBindGroupLayoutDescriptor layout_d = WGPU_BIND_GROUP_LAYOUT_DESCRIPTOR_INIT;
    layout_d.entryCount = 5;
    layout_d.entries = entries;
    effect_layout = wgpuDeviceCreateBindGroupLayout(device, &layout_d);
    WGPUPipelineLayoutDescriptor pipeline_layout_d = WGPU_PIPELINE_LAYOUT_DESCRIPTOR_INIT;
    pipeline_layout_d.bindGroupLayoutCount = 1;
    pipeline_layout_d.bindGroupLayouts = &effect_layout;
    effect_pipeline_layout = wgpuDeviceCreatePipelineLayout(device, &pipeline_layout_d);
    WGPUSamplerDescriptor sampler_d = WGPU_SAMPLER_DESCRIPTOR_INIT;
    sampler_d.magFilter = WGPUFilterMode_Linear;
    sampler_d.minFilter = WGPUFilterMode_Linear;
    soft = wgpuDeviceCreateSampler(device, &sampler_d);
}

// Opens the page's canvas, compiles the quads' shader and makes the layouts every
// pipeline shares, and the white pixel. Returns 0, or the number of the step that failed.
int frost_webgpu_open(uint32_t width, uint32_t height, const char *quads, size_t quads_len) {
    device = emscripten_webgpu_get_device();
    if (!device) return 1;
    queue = wgpuDeviceGetQueue(device);

    WGPUInstance instance = wgpuCreateInstance(NULL);
    WGPUEmscriptenSurfaceSourceCanvasHTMLSelector canvas =
        WGPU_EMSCRIPTEN_SURFACE_SOURCE_CANVAS_HTML_SELECTOR_INIT;
    canvas.selector = text("#canvas");
    WGPUSurfaceDescriptor surface_d = WGPU_SURFACE_DESCRIPTOR_INIT;
    surface_d.nextInChain = &canvas.chain;
    surface = wgpuInstanceCreateSurface(instance, &surface_d);
    if (!surface) return 2;

    // The first format listed is the one the browser prefers for a canvas: BGRA on some
    // systems, RGBA on others. Both store the bytes they are given, with no conversion.
    WGPUSurfaceCapabilities capabilities = WGPU_SURFACE_CAPABILITIES_INIT;
    if (wgpuSurfaceGetCapabilities(surface, NULL, &capabilities) != WGPUStatus_Success ||
        capabilities.formatCount == 0) {
        return 3;
    }
    format = capabilities.formats[0];
    wgpuSurfaceCapabilitiesFreeMembers(capabilities);
    frost_webgpu_resize(width, height);

    // The engine's WGSL goes to the browser as it is; there is no translator here.
    shader = compile(quads, quads_len, "frost quad");
    if (!shader) return 4;

    WGPUBindGroupLayoutEntry entry = WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT;
    entry.binding = 0;
    entry.visibility = WGPUShaderStage_Vertex;
    entry.buffer.type = WGPUBufferBindingType_Uniform;
    WGPUBindGroupLayoutDescriptor layout_d = WGPU_BIND_GROUP_LAYOUT_DESCRIPTOR_INIT;
#ifdef FROST_LIGHTS2D
    uniform_layout = lit_uniform_layout(&entry, &layout_d);
#else
    layout_d.entryCount = 1;
    layout_d.entries = &entry;
    uniform_layout = wgpuDeviceCreateBindGroupLayout(device, &layout_d);
#endif

    WGPUBindGroupLayoutEntry image_entries[2] = {WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT,
                                                 WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT};
    image_entries[0].binding = 0;
    image_entries[0].visibility = WGPUShaderStage_Fragment;
    image_entries[0].texture.sampleType = WGPUTextureSampleType_Float;
    image_entries[0].texture.viewDimension = WGPUTextureViewDimension_2D;
    image_entries[1].binding = 1;
    image_entries[1].visibility = WGPUShaderStage_Fragment;
    image_entries[1].sampler.type = WGPUSamplerBindingType_Filtering;
    WGPUBindGroupLayoutDescriptor image_layout_d = WGPU_BIND_GROUP_LAYOUT_DESCRIPTOR_INIT;
    image_layout_d.entryCount = 2;
    image_layout_d.entries = image_entries;
    image_layout = wgpuDeviceCreateBindGroupLayout(device, &image_layout_d);

    WGPUPipelineLayoutDescriptor pipeline_layout_d = WGPU_PIPELINE_LAYOUT_DESCRIPTOR_INIT;
    open_effects();

    // The white pixel, kept in slot 0, which is never given out; the backdrop where there
    // is none.
    open_shelves();
    const uint8_t white[4] = {255, 255, 255, 255};
    uint32_t one[5] = {1, 1, 1, 0, 0};
    if (frost_webgpu_image(one, 1, 0, white, 0) != 1) return 6;
    pictures[0] = pictures[1];
    pictures[1] = (Picture){0};
    WGPUTextureView view = picture_view(0);
    white_backdrop = bound_picture(backdrop_layout, view, NULL);
    wgpuTextureViewRelease(view);
    if (!backdrop_layout || !shelf_layout || !mixing_layout || !white_backdrop) return 6;
    WGPUBindGroupLayout layouts[3] = {uniform_layout, backdrop_layout, shelf_layout};
    pipeline_layout_d.bindGroupLayoutCount = 3;
    pipeline_layout_d.bindGroupLayouts = layouts;
    pipeline_layout = wgpuDeviceCreatePipelineLayout(device, &pipeline_layout_d);
    layouts[2] = mixing_layout;
    mixing_pipeline_layout = wgpuDeviceCreatePipelineLayout(device, &pipeline_layout_d);
    return 0;
}

#include "browser_cull.h"

// Makes a buffer of `bytes`: for vertices (`usage` 0), uniforms (1) or indices (2).
// Returns its number, or UINT32_MAX when there is no memory for the table.
uint32_t frost_webgpu_buffer(uint64_t bytes, int usage) {
    WGPUBufferDescriptor d = WGPU_BUFFER_DESCRIPTOR_INIT;
    d.label = text("frost buffer");
    d.size = bytes;
    d.usage = (usage == 1 ? WGPUBufferUsage_Uniform : usage == 2 ? WGPUBufferUsage_Index : WGPUBufferUsage_Vertex) |
              WGPUBufferUsage_CopyDst | WGPUBufferUsage_CopySrc | (usage == 3 ? WGPUBufferUsage_Storage : 0);
    WGPUBuffer buffer = wgpuDeviceCreateBuffer(device, &d);
    return put((void **)&buffers, &buffer_count, &buffer, sizeof buffer);
}

// Writes `size` bytes at a byte offset in a buffer.
void frost_webgpu_write(uint32_t buffer, uint64_t offset, const void *bytes, size_t size) {
    if (buffer < buffer_count && buffers[buffer] && size) wgpuQueueWriteBuffer(queue, buffers[buffer], offset, bytes, size);
}

// Lets go of a buffer. Its number may be given out again.
void frost_webgpu_copy(uint32_t from, uint32_t to, uint64_t read, uint64_t write, uint64_t bytes) {
    if (!encoder) encoder = wgpuDeviceCreateCommandEncoder(device, NULL);
    wgpuCommandEncoderCopyBufferToBuffer(encoder, buffers[from], read, buffers[to], write, bytes);
}

void frost_webgpu_buffer_free(uint32_t buffer) {
    if (buffer >= buffer_count || !buffers[buffer]) return;
    wgpuBufferDestroy(buffers[buffer]);
    wgpuBufferRelease(buffers[buffer]);
    buffers[buffer] = NULL;
}

// Binds a 16-byte uniform buffer as group 0 of the quads. Returns the bind group's number.
uint32_t frost_webgpu_uniforms(uint32_t buffer) {
    WGPUBindGroupEntry bound = WGPU_BIND_GROUP_ENTRY_INIT;
    bound.binding = 0;
    bound.buffer = buffer < buffer_count ? buffers[buffer] : NULL;
    bound.size = 16;
    WGPUBindGroupDescriptor d = WGPU_BIND_GROUP_DESCRIPTOR_INIT;
    d.layout = uniform_layout;
#ifdef FROST_LIGHTS2D
    WGPUBindGroup group = lit_uniforms(&d, &bound);
#else
    d.entryCount = 1;
    d.entries = &bound;
    WGPUBindGroup group = wgpuDeviceCreateBindGroup(device, &d);
#endif
    return put((void **)&groups, &group_count, &group, sizeof group);
}

// Makes a target `width` by `height` that passes draw into and effects read: 8-bit
// colour (`kind` 0), 16-bit float colour (1) or 32-bit float depth (2). Returns its
// number.
uint32_t frost_webgpu_target(int kind, uint32_t width, uint32_t height, uint32_t samples, int canvas) {
    WGPUTextureDescriptor d = WGPU_TEXTURE_DESCRIPTOR_INIT;
    d.label = text("frost graph target");
    d.size = (WGPUExtent3D){width, height, 1};
    d.format = kind == 2 ? WGPUTextureFormat_Depth32Float
             : kind == 1 ? WGPUTextureFormat_RGBA16Float
                         : WGPUTextureFormat_RGBA8Unorm;
    if (canvas) d.format = format;
    d.sampleCount = samples;
    // Every kind is read too: the sun's shadow map is a depth target.
    d.usage = WGPUTextureUsage_RenderAttachment | (samples == 1 ? WGPUTextureUsage_TextureBinding : 0);
    mask_target(&d, kind);
    Target target;
    target.texture = wgpuDeviceCreateTexture(device, &d);
    target.view = wgpuTextureCreateView(target.texture, NULL);
    return put((void **)&targets, &target_count, &target, sizeof target);
}

// Lets go of a target. Its number may be given out again.
void frost_webgpu_target_free(uint32_t target) {
    if (target >= target_count || !targets[target].texture) return;
    wgpuTextureViewRelease(targets[target].view);
    wgpuTextureDestroy(targets[target].texture);
    wgpuTextureRelease(targets[target].texture);
    targets[target] = (Target){NULL, NULL};
}

// Group 0 of an effect: two targets, the effects' sampler, its uniforms, a third target.
// Returns its number.
uint32_t frost_webgpu_effect(uint32_t first, uint32_t second, uint32_t third, uint32_t uniforms) {
    if (first >= target_count || second >= target_count || third >= target_count || uniforms >= buffer_count)
        return UINT32_MAX;
    WGPUBindGroupEntry bound[5] = {WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT,
                                   WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT};
    for (uint32_t i = 0; i < 5; i++) bound[i].binding = i;
    bound[0].textureView = targets[first].view;
    bound[1].textureView = targets[second].view;
    bound[2].sampler = soft;
    bound[3].buffer = buffers[uniforms];
    bound[3].size = 144;  // size, threshold, strength, the lens, eight more, then taa's (run.rs EFFECT_BYTES)
    bound[4].textureView = targets[third].view;
    WGPUBindGroupDescriptor d = WGPU_BIND_GROUP_DESCRIPTOR_INIT;
    d.layout = effect_layout;
    d.entryCount = 5;
    d.entries = bound;
    WGPUBindGroup group = wgpuDeviceCreateBindGroup(device, &d);
    return put((void **)&groups, &group_count, &group, sizeof group);
}

#include "browser_glass.h"

// Lets go of a bind group. Its number may be given out again.
void frost_webgpu_group_free(uint32_t group) {
    if (group >= group_count || !groups[group]) return;
    wgpuBindGroupRelease(groups[group]);
    groups[group] = NULL;
}

static const WGPUBlendState over_premultiplied = {
    {WGPUBlendOperation_Add, WGPUBlendFactor_One, WGPUBlendFactor_OneMinusSrcAlpha},
    {WGPUBlendOperation_Add, WGPUBlendFactor_One, WGPUBlendFactor_OneMinusSrcAlpha}};

#include "browser_quads.h"

// Builds the quad pipeline for one target format; with `shapes`, the shapes' pipeline,
// which reads a second buffer (batch.rs's pack_shapes) beside the instance.
static void quad_pipeline(WGPUTextureFormat into, int asked) {
    // Below 16, which; above, how it meets a mask's stencil (browser_mask.h).
    int shapes = asked & 15, stencil = asked >> 4;
    WGPUVertexAttribute attributes[7], shape[8];
    WGPUVertexBufferLayout buffers[2];
    quad_buffers(attributes, shape, buffers);

    // The shader multiplies colour by alpha (see quad.wgsl): "over", as in gfx.rs.
    WGPUColorTargetState target = WGPU_COLOR_TARGET_STATE_INIT;
    target.format = into;
    target.blend = &over_premultiplied;
    target.writeMask = WGPUColorWriteMask_All;
    WGPUFragmentState fragment = WGPU_FRAGMENT_STATE_INIT;
    fragment.module = shader;
    fragment.entryPoint = text(shapes == 1 ? "shape_fragment" : shapes == 3 ? "mixed_fragment" : "fragment");
    fragment.targetCount = 1;
    fragment.targets = &target;

    WGPURenderPipelineDescriptor pipeline_d = WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;
    pipeline_d.label = text("frost quad");
    pipeline_d.layout = shapes == 3 ? mixing_pipeline_layout : pipeline_layout;
    pipeline_d.vertex.module = shader;
    pipeline_d.vertex.entryPoint = text(shapes == 1 ? "shape_vertex" : "vertex");
    pixel_entries(shapes, &fragment, &pipeline_d.vertex);
#ifdef FROST_LIGHTS2D
    lit_entries(shapes, &fragment, &pipeline_d.vertex, attributes);
#endif
    pipeline_d.vertex.bufferCount = shapes == 1 ? 2 : 1;
    pipeline_d.vertex.buffers = buffers;
    pipeline_d.primitive.topology = WGPUPrimitiveTopology_TriangleStrip;
    pipeline_d.fragment = &fragment;
    WGPUDepthStencilState masked;
    mask_state(shapes, stencil, &pipeline_d, &masked, &target, &fragment);
    made(&pipeline_d);
}

// Builds an effect's pipeline, by its entry point in effect.wgsl, for one target format.
static void effect_pipeline(WGPUShaderModule module, WGPUTextureFormat into, int over, int pictured) {
    // An effect writes every pixel of its target whole; an outline's ring is laid over it.
    WGPUColorTargetState target = WGPU_COLOR_TARGET_STATE_INIT;
    target.format = into;
    if (over) target.blend = &over_premultiplied;
    target.writeMask = WGPUColorWriteMask_All;
    WGPUFragmentState fragment = WGPU_FRAGMENT_STATE_INIT;
    fragment.module = module;
    fragment.entryPoint = text("run");
    fragment.targetCount = 1;
    fragment.targets = &target;
    WGPURenderPipelineDescriptor pipeline_d = WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;
    pipeline_d.label = text("frost effect");
    pipeline_d.layout = pictured ? effect_pictured_layout : effect_pipeline_layout;
    pipeline_d.vertex.module = module;
    pipeline_d.vertex.entryPoint = text("cover");
    pipeline_d.primitive.topology = WGPUPrimitiveTopology_TriangleList;
    pipeline_d.fragment = &fragment;
    made(&pipeline_d);
}

// Asks for the quads' pipeline, or with `shapes` the shapes', for 8-bit colour (the canvas
// and an 8-bit target) or, with `half`, for a 16-bit float target. Returns its number, or
// UINT32_MAX with no memory for it.
uint32_t frost_webgpu_pipeline(int half, int shapes) {
    return ask((Recipe){.kind = QUADS, .half = half, .a = shapes});
}

static int sprite_layout(int pictured);
static int open_meshes(void);

// Asks for the pipeline of a module of one function of the game's or the engine's, as
// frost_webgpu_pipeline does: from `wgsl`, an effect's (its function, then effect.wgsl) run
// over its target for `how` 0, with its own pictures as group 1 for 4, or laid over it for
// 1 (an outline's ring), or a material's sprites' (its `fragment`, its own pictures,
// sprite.wgsl) for 2, with its pictures as group 3 for 3 (browser_sprite.h). Returns its
// number, or UINT32_MAX when the browser refused its module.
uint32_t frost_webgpu_effect_pipeline(const char *wgsl, size_t wgsl_len, int half, int how) {
    int sprite = how == 2 || how == 3;
    if (sprite && !sprite_layout(how == 3)) return UINT32_MAX;
    if (how == 4 && !open_meshes()) return UINT32_MAX;
    WGPUShaderModule module = compile(wgsl, wgsl_len, sprite ? "frost sprite" : "frost effect");
    if (!module) return UINT32_MAX;
    Recipe recipe = {.kind = EFFECT, .half = half, .a = how == 1, .pictured = (uint8_t)(how == 4), .module = module};
    if (sprite) recipe = (Recipe){.kind = SPRITE, .half = half, .pictured = (uint8_t)(how == 3), .module = module};
    uint32_t made = ask(recipe);
    wgpuShaderModuleRelease(module);
    return made;
}


#include "browser_skin.h"
#ifdef FROST_BAKED
#include "browser_baked.h"
#include "browser_relight.h"
#endif
#include "browser_paint.h"
#include "browser_sprite.h"
#ifdef FROST_MIRROR
#include "browser_mirror.h"
#endif

// Binds the meshes' view, a uniform buffer, as their group 0, with the depth target
// `shadow` as the sun's map (UINT32_MAX: the pixel never read), the target `shade` as
// the ambient occlusion (UINT32_MAX: a white pixel), the joints picture `joints`, the
// depth target `atlas` as the shadow atlas and the physical sky's data. Returns the
// group's number.
#include "browser_sky.h"

// Binds the view, a uniform buffer, and the joints picture `joints` as group 0 of the
// shadow pass. Returns its number.
uint32_t frost_webgpu_shadow_group(uint32_t buffer, uint32_t joints) {
    if (buffer >= buffer_count || !shadow_layout) return UINT32_MAX;
    WGPUBindGroupEntry bound[2] = {WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT};
    bound[0].binding = 0;
    bound[0].buffer = buffers[buffer];
    bound[1].binding = 6;
    bound[1].textureView = joints_view(joints);
    WGPUBindGroupDescriptor d = WGPU_BIND_GROUP_DESCRIPTOR_INIT;
    d.layout = shadow_layout;
    d.entryCount = 2;
    d.entries = bound;
    WGPUBindGroup group = wgpuDeviceCreateBindGroup(device, &d);
    return put((void **)&groups, &group_count, &group, sizeof group);
}

// Builds one lit-mesh pipeline, as gfx.rs's mesh.rs does: corners of place, normal and
// colour; instances of three rows and a colour; reversed depth when `depth`.
// With `into` WGPUTextureFormat_Undefined, the sun's shadow pipeline instead: the same
// corners, `shadow_vertex`, into reversed depth alone. With `ground` a ground's tiles (1 in
// its layers, 2 in its colour, 4 in its painted layers): corners of a height and a folded normal, `ground_vertex`;
// with `ground` 5 its grass: a mesh's corners, `grass_vertex` and `grass_fragment`, both faces.
// With `adds` 3, lit as with 0, testing depth without writing it (a see-through thing);
// with 4 and 5 the same, drawing only the faces turned away and only those turned to the eye.
// With `adds` 1, specks, testing depth without writing it; with 2, how
// far ahead each surface is, the four bytes of a number, never blended (10: and each
// surface's motion as a second, half-float target, motion.wgsl); with 6, depth
// alone (the prepass); with 7 and 8, an outline's hull before its thing and after it
// (outline.wgsl); with 9, the depth reset before a view model, and 11 that of a distance pass
// for `taa` (reset.wgsl).
// With 16 more, a see-through thing's or a speck's alpha is blended as mesh.rs's MARKED (a
// pass `taa` steadies: the target's alpha is what nothing see-through covers).
static void mesh_pipeline(WGPUShaderModule module, WGPUTextureFormat into, int depth, int ground, int adds, uint32_t samples, uint32_t faces, int coverage, int pictured) {
    int marks = adds & 16;
    adds &= 15;
    if (adds == 9 || adds == 11) { reset_pipeline(module, into, samples, adds == 11); return; } // browser_paint.h
    int moving = adds == 10;
    if (moving) adds = 2;
    int shadow = into == WGPUTextureFormat_Undefined;
    // A shadow pipeline with `ground` 3 clears a square of its map to far (kept.rs): no
    // corners, one triangle, `far_vertex`, written whatever the depth there.
    int far = shadow && ground == 3;
    if (far) ground = 0;
    int prepass = adds == 6;
    int outline = adds == 7 || adds == 8; // a hull before its thing and after it (outlines.rs)
    int grass = ground == 5;
    if (grass) ground = 0;
    WGPUVertexAttribute tiled[2] = {WGPU_VERTEX_ATTRIBUTE_INIT, WGPU_VERTEX_ATTRIBUTE_INIT};
    tiled[0].format = WGPUVertexFormat_Float32;
    tiled[1].format = WGPUVertexFormat_Snorm16x2;
    tiled[1].offset = 4;
    tiled[1].shaderLocation = 1;
    // Place, normal, colour, the two uvs and tangent, as batch.rs packs a corner.
    WGPUVertexAttribute corner[5] = {WGPU_VERTEX_ATTRIBUTE_INIT, WGPU_VERTEX_ATTRIBUTE_INIT,
                                     WGPU_VERTEX_ATTRIBUTE_INIT, WGPU_VERTEX_ATTRIBUTE_INIT,
                                     WGPU_VERTEX_ATTRIBUTE_INIT};
    const WGPUVertexFormat corner_formats[5] = {WGPUVertexFormat_Float32x3, WGPUVertexFormat_Float32x3,
                                                WGPUVertexFormat_Uint8x4, WGPUVertexFormat_Float32x4,
                                                WGPUVertexFormat_Float32x4};
    const uint64_t corner_offsets[5] = {0, 12, 24, 28, 44};
    const uint32_t corner_locations[5] = {0, 1, 2, 7, 9};
    for (uint32_t i = 0; i < 5; i++) {
        corner[i].format = corner_formats[i];
        corner[i].offset = corner_offsets[i];
        corner[i].shaderLocation = corner_locations[i];
    }
    // Three rows, a colour, the thing's own four numbers, its own look, its emission, a
    // tile's place, its skin (browser_skin.h) and what its uv is moved by.
    WGPUVertexAttribute instance[10] = {WGPU_VERTEX_ATTRIBUTE_INIT, WGPU_VERTEX_ATTRIBUTE_INIT,
                                        WGPU_VERTEX_ATTRIBUTE_INIT, WGPU_VERTEX_ATTRIBUTE_INIT,
                                        WGPU_VERTEX_ATTRIBUTE_INIT, WGPU_VERTEX_ATTRIBUTE_INIT,
                                        WGPU_VERTEX_ATTRIBUTE_INIT, WGPU_VERTEX_ATTRIBUTE_INIT,
                                        WGPU_VERTEX_ATTRIBUTE_INIT, WGPU_VERTEX_ATTRIBUTE_INIT};
    const uint32_t after[6] = {52, 68, 84, 100, 116, 120};
    const uint32_t at[6] = {8, 10, 11, 12, 13, 15};
    for (uint32_t i = 0; i < 10; i++) {
        instance[i].format = i == 3 ? WGPUVertexFormat_Uint8x4 : i == 8 ? WGPUVertexFormat_Uint32 : i == 9 ? WGPUVertexFormat_Float32x2 : WGPUVertexFormat_Float32x4;
        instance[i].offset = i < 4 ? 16 * i : after[i - 4];
        instance[i].shaderLocation = i < 4 ? 3 + i : at[i - 4];
    }
    WGPUVertexBufferLayout layouts[3] = {WGPU_VERTEX_BUFFER_LAYOUT_INIT, WGPU_VERTEX_BUFFER_LAYOUT_INIT, WGPU_VERTEX_BUFFER_LAYOUT_INIT};
    layouts[0].stepMode = WGPUVertexStepMode_Vertex;
    layouts[0].arrayStride = ground ? 8 : 60;
    layouts[0].attributeCount = ground ? 2 : 5;
    layouts[0].attributes = ground ? tiled : corner;
    layouts[1].stepMode = WGPUVertexStepMode_Instance;
    layouts[1].arrayStride = 128;
    layouts[1].attributeCount = 10;
    layouts[1].attributes = instance;
    WGPUVertexAttribute smoothed = WGPU_VERTEX_ATTRIBUTE_INIT;
    smoothed.format = WGPUVertexFormat_Float32x3;
    smoothed.shaderLocation = 14;
    layouts[2].stepMode = WGPUVertexStepMode_Vertex;
    layouts[2].arrayStride = 12;
    layouts[2].attributeCount = 1;
    layouts[2].attributes = &smoothed;

    // A see-through part writes its colour premultiplied by its alpha, blended over what is
    // behind it; any other writes alpha 1, which this blend leaves as it is (as mesh.rs).
    // A speck's alpha is how much it covers what is behind it: 0 adds its light.
    WGPUBlendState blend = {
        {WGPUBlendOperation_Add, WGPUBlendFactor_One, WGPUBlendFactor_OneMinusSrcAlpha},
        {WGPUBlendOperation_Add, WGPUBlendFactor_One, WGPUBlendFactor_OneMinusSrcAlpha}};
    WGPUColorTargetState target = WGPU_COLOR_TARGET_STATE_INIT;
    target.format = into;
    target.blend = &blend;
    target.writeMask = WGPUColorWriteMask_All;
    if (marks && (adds == 1 || (adds >= 3 && adds <= 5))) {
        blend.alpha = (WGPUBlendComponent){WGPUBlendOperation_Add, WGPUBlendFactor_Zero, WGPUBlendFactor_OneMinusSrcAlpha};
    }
    if (adds == 2 || coverage) target.blend = NULL;
    WGPUFragmentState fragment = WGPU_FRAGMENT_STATE_INIT;
    fragment.module = module;
    fragment.entryPoint = text(moving ? (ground ? "ground_moving_distance_fragment" : "moving_distance_fragment")
                               : adds == 2 ? (ground ? "ground_distance_fragment" : "distance_fragment")
                               : outline ? "outline_fragment"
                               : ground == 1 ? "ground_fragment"
                               : ground == 4 ? "painted_fragment"
                               : grass ? "grass_fragment"
                               : adds == 1 ? "speck_fragment" : "mesh_fragment");
    WGPUColorTargetState targets[2] = {target, WGPU_COLOR_TARGET_STATE_INIT};
    targets[1].format = WGPUTextureFormat_RGBA16Float;
    targets[1].writeMask = WGPUColorWriteMask_All;
    fragment.targetCount = moving ? 2 : 1;
    fragment.targets = targets;
    WGPUDepthStencilState tested = WGPU_DEPTH_STENCIL_STATE_INIT;
    tested.format = WGPUTextureFormat_Depth32Float;
    // A speck (1) and a see-through thing (3, lit as 0 is) test depth and write none.
    tested.depthWriteEnabled = (adds == 1 || (adds >= 3 && adds <= 5) || adds == 7) ? WGPUOptionalBool_False : WGPUOptionalBool_True;
    // Reversed: nearer is more. A hull decides itself what hides it (outline.wgsl).
    tested.depthCompare = (outline || far) ? WGPUCompareFunction_Always : WGPUCompareFunction_Greater;
    tested.depthBias = (prepass || moving) ? -64 : 0; // `taa`'s distance may fill the lit pass's depth (steady.rs)

    WGPURenderPipelineDescriptor pipeline_d = WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;
    pipeline_d.label = text(shadow ? "frost shadow" : "frost mesh");
    pipeline_d.layout = far ? far_pipeline_layout : shadow ? shadow_pipeline_layout : pictured ? pictured_pipeline_layout : mesh_pipeline_layout;
#ifdef FROST_BAKED
    // `pictured`'s second bit: a game with baked light's, over the view with its grid.
    if (!far && !shadow && pictured & 2) {
        pipeline_d.layout = pictured & 1 ? baked_pictured_pipeline_layout : baked_mesh_pipeline_layout;
    }
#endif
    pipeline_d.vertex.module = module;
    pipeline_d.vertex.entryPoint = text(far ? "far_vertex"
                                        : shadow ? (ground ? "ground_shadow_vertex" : "shadow_vertex")
                                               : outline ? "outline_vertex"
                                               : grass ? "grass_vertex"
                                               : (ground ? "ground_vertex" : "mesh_vertex"));
    pipeline_d.vertex.bufferCount = far ? 0 : outline ? 3 : 2;
    pipeline_d.vertex.buffers = layouts;
    pipeline_d.primitive.topology = WGPUPrimitiveTopology_TriangleList;
    pipeline_d.primitive.cullMode = faces ? WGPUCullMode_Back : WGPUCullMode_None;
    pipeline_d.primitive.frontFace = faces == 2 ? WGPUFrontFace_CW : WGPUFrontFace_CCW;
    if (adds == 4) pipeline_d.primitive.cullMode = WGPUCullMode_Front;
    if (adds == 5) pipeline_d.primitive.cullMode = WGPUCullMode_Back;
    if (outline) pipeline_d.primitive.cullMode = WGPUCullMode_Front;
    pipeline_d.multisample.count = samples;
    pipeline_d.multisample.alphaToCoverageEnabled = coverage;
    if (depth || shadow) pipeline_d.depthStencil = &tested;
    pipeline_d.fragment = (shadow || prepass) ? NULL : &fragment;
    made(&pipeline_d);
}

// Asks for the lit meshes' pipeline from `wgsl` (the engine's shader with a material's
// functions) for 8-bit colour (the canvas and an 8-bit target) or, with `half`, a 16-bit
// float target, tested against depth when `depth`, a ground's tiles when `ground` (1 in its
// layers, 2 in its colour), with a group of the material's own pictures when `pictured`
// (its first bit; the second, with baked light: over the view of a game with it).
// Returns its number, or UINT32_MAX when the browser refused its module.
uint32_t frost_webgpu_mesh_pipeline(const char *wgsl, size_t wgsl_len, int half, int depth, int ground, int adds, uint32_t samples, uint32_t faces, int coverage, int pictured) {
    if (!open_meshes()) return UINT32_MAX;
    WGPUShaderModule module = compile(wgsl, wgsl_len, "frost mesh");
    if (!module) return UINT32_MAX;
    uint32_t made = ask((Recipe){.kind = MESH, .half = half, .a = depth, .b = ground, .c = adds, .d = coverage,
                                 .pictured = pictured, .samples = samples, .faces = faces, .module = module});
    wgpuShaderModuleRelease(module);
    return made;
}

// Asks for the sun's shadow pipeline from `wgsl` (the engine's shader with a material's
// functions), a ground's tiles' when `ground`, a square cleared to far when 3. Returns its number, or UINT32_MAX when the
// browser refused its module.
uint32_t frost_webgpu_shadow_pipeline(const char *wgsl, size_t wgsl_len, int ground) {
    if (!open_meshes()) return UINT32_MAX;
    WGPUShaderModule module = compile(wgsl, wgsl_len, "frost shadow");
    if (!module) return UINT32_MAX;
    uint32_t made = ask((Recipe){.kind = MESH, .shadow = 1, .a = 1, .b = ground, .samples = 1, .module = module});
    wgpuShaderModuleRelease(module);
    return made;
}

// Begins a frame: the canvas's texture is taken by its first pass into the canvas, when
// every pass before it and that pass have their pipelines built; else the frame leaves the
// canvas as it is. Begins warming what no frame asked for yet.
void frost_webgpu_frame(void) {
    frame_missing = 0;
    frame_shown = 0;
    warm();
}

// Takes the canvas's texture for the frame being drawn. Returns 1, or 0 when the canvas
// has none to give and the frame is not shown.
static int take_canvas(void) {
    WGPUSurfaceTexture frame = WGPU_SURFACE_TEXTURE_INIT;
    wgpuSurfaceGetCurrentTexture(surface, &frame);
    if (frame.status != WGPUSurfaceGetCurrentTextureStatus_SuccessOptimal &&
        frame.status != WGPUSurfaceGetCurrentTextureStatus_SuccessSuboptimal) {
        return 0;
    }
    frame_texture = frame.texture;
    frame_view = wgpuTextureCreateView(frame.texture, NULL);
    return 1;
}

// Commands of a pass, four numbers each: what to do, then up to three numbers for it.
enum {
    SET_PIPELINE = 1,
    SET_UNIFORMS = 2,
    SET_PICTURE = 3,
    SET_INSTANCES = 4,
    DRAW = 5,
    SET_EFFECT = 6,
    SET_SHAPES = 7,
    SET_MESH = 8,
    DRAW_MESH = 9,
    SET_MESH_INSTANCES = 10,
    SET_PAINT = 11,
    SET_TILE = 12,
    SET_TILE_INDICES = 13,
    SET_VIEWPORT = 14,
    SET_HULL = 15,
    SET_SCISSOR = 16,
    SET_MATERIAL = 17,
    SET_BACKDROP = 18,
    SET_STENCIL = 19,
    SET_SHELVES = 20,
    SET_SHELVES_LAST = 21
};

// Draws one pass into the frame's canvas texture (`into` CANVAS) or into a target,
// cleared first to `clear` (red, green, blue, alpha from 0 to 1) when it is not NULL, by
// running `count` commands of four numbers each. A picture is named by its number, 0
// being the white pixel.
// `depth` is the depth target's number, its top bit set when the pass clears it first, or
// UINT32_MAX for none. A mesh is set by its two buffers and how many corners it names,
// then drawn for a run of instances; a tile of a tiled mesh by its run of its level's
// corners (first byte and length), then the level's 16-bit triangles and how many.
#include "browser_indirect.h"

// `beside` is a second target the pass's pipelines write, cleared to zeros first (a
// distance pass's motion, run/steady.rs), or UINT32_MAX.
void frost_webgpu_pass(uint32_t into, uint32_t beside, uint32_t depth, const double *clear, const uint32_t *commands, uint32_t count, uint32_t multisample) {
    // A pass whose pipelines are not all built leaves out what they draw: in a frame
    // that is not shown (browser_later.h).
    frame_missing |= !pass_ready(commands, count, into == CANVAS);
    if (into == CANVAS && !frame_view && (frame_missing || !take_canvas())) {
        frame_missing = 1;
        return;
    }
    WGPUTextureView view = into == CANVAS ? frame_view : into < target_count ? targets[into].view : NULL;
    if (!view && into != NOTHING) return;
    if (!encoder) encoder = wgpuDeviceCreateCommandEncoder(device, NULL);
    WGPURenderPassColorAttachment color = WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;
    // The samples' target, with the top bit set when no later pass draws into them: then
    // they are resolved and not written out.
    uint32_t sampled = multisample == UINT32_MAX ? UINT32_MAX : multisample & 0x7fffffff;
    color.view = sampled < target_count ? targets[sampled].view : view;
    color.resolveTarget = sampled < target_count ? view : NULL;
    color.loadOp = clear ? WGPULoadOp_Clear : WGPULoadOp_Load;
    color.storeOp = sampled < target_count && (multisample >> 31) ? WGPUStoreOp_Discard : WGPUStoreOp_Store;
    if (clear) color.clearValue = (WGPUColor){clear[0], clear[1], clear[2], clear[3]};
    WGPURenderPassColorAttachment colors[2] = {color, WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT};
    colors[1].view = beside < target_count ? targets[beside].view : NULL;
    colors[1].loadOp = WGPULoadOp_Clear;
    colors[1].storeOp = WGPUStoreOp_Store;
    colors[1].clearValue = (WGPUColor){0.0, 0.0, 0.0, 0.0};
    WGPURenderPassDescriptor pass_d = WGPU_RENDER_PASS_DESCRIPTOR_INIT;
    pass_d.label = text("frost pass");
    pass_d.colorAttachmentCount = into == NOTHING ? 0 : colors[1].view ? 2 : 1;
    pass_d.colorAttachments = into == NOTHING ? NULL : colors;
    WGPURenderPassDepthStencilAttachment tested = WGPU_RENDER_PASS_DEPTH_STENCIL_ATTACHMENT_INIT;
    uint32_t depth_target = depth & 0x7fffffff;
    if (depth != UINT32_MAX && depth_target < target_count && targets[depth_target].view) {
        tested.view = targets[depth_target].view;
        // Reversed depth: far is 0.
        tested.depthLoadOp = (depth >> 31) ? WGPULoadOp_Clear : WGPULoadOp_Load;
        tested.depthStoreOp = WGPUStoreOp_Store;
        tested.depthClearValue = 0.0f;
        mask_pass(&tested, targets[depth_target].texture);
        pass_d.depthStencilAttachment = &tested;
    }
    uint32_t mesh_count = 0, instance_buffer = UINT32_MAX;
    int unbuilt = 0;
    uint64_t argument = prepare_indirect(commands, count);
    WGPURenderPassEncoder pass = wgpuCommandEncoderBeginRenderPass(encoder, &pass_d);
    for (uint32_t i = 0; i < count; i++) {
        const uint32_t *c = commands + 4 * i;
        switch (c[0]) {
        case SET_PIPELINE:
            unbuilt = 1;
            if (c[1] < pipeline_count) {
                WGPURenderPipeline pipeline = into == CANVAS ? pipelines[c[1]].canvas : pipelines[c[1]].target;
                if (pipeline) wgpuRenderPassEncoderSetPipeline(pass, pipeline);
                unbuilt = !pipeline;
            }
            break;
        case SET_UNIFORMS:
            // No backdrop but a glass box's own (SET_BACKDROP).
            wgpuRenderPassEncoderSetBindGroup(pass, 1, white_backdrop, 0, NULL);
            // Fall through: the uniforms are group 0, as an effect's are.
        case SET_EFFECT:
            if (c[1] < group_count && groups[c[1]]) wgpuRenderPassEncoderSetBindGroup(pass, 0, groups[c[1]], 0, NULL);
            break;
        case SET_MATERIAL: {
            // Own two pictures, their numbers in one word (0: white), as group c[2].
            const uint32_t slots[2] = {c[1] & 0xffff, c[1] >> 16};
            bind_material(pass, slots, c[2]);
            break;
        }
        case SET_BACKDROP:  // a target as group 1 (browser_glass.h)
            if (c[1] < group_count && groups[c[1]]) wgpuRenderPassEncoderSetBindGroup(pass, 1, groups[c[1]], 0, NULL);
            break;
        case SET_PICTURE:  // a picture's shelf, or with c[3] a light's cookie
            bind_picture(pass, c[1], c[2], c[3]);
            break;
        case SET_SHELVES:  // the quads' shelves, two to a word; SET_SHELVES_LAST binds them
        case SET_SHELVES_LAST:
            for (int i = 0; i < 6 && c[0] == SET_SHELVES; i++) shelves_asked[i] = c[1 + i / 2] >> (i % 2 * 16) & 0xffff;
            if (c[0] == SET_SHELVES_LAST) {
                shelves_asked[6] = c[1] & 0xffff, shelves_asked[7] = c[1] >> 16;
                bind_shelves(pass, c[2]);
            }
            break;
#ifdef FROST_MIRROR
        case SET_MIRROR:  // a flat mirror's target and taa's kept picture as group 3 (browser_mirror.h)
            bind_mirror(pass, c[1], c[2]);
            break;
#endif
        case SET_INSTANCES:
        case SET_SHAPES:
            if (c[1] < buffer_count && buffers[c[1]]) {
                uint64_t bytes = (uint64_t)c[2] | ((uint64_t)c[3] << 32);
                wgpuRenderPassEncoderSetVertexBuffer(pass, c[0] == SET_SHAPES ? 1 : 0, buffers[c[1]], 0, bytes);
            }
            break;
        case DRAW:
            if (!unbuilt) wgpuRenderPassEncoderDraw(pass, c[1], c[3], 0, c[2]);
            break;
        case SET_MESH_INSTANCES:
            instance_buffer = c[1];
            if (c[1] < buffer_count && buffers[c[1]]) {
                uint64_t bytes = (uint64_t)c[2] | ((uint64_t)c[3] << 32);
                wgpuRenderPassEncoderSetVertexBuffer(pass, 1, buffers[c[1]], 0, bytes);
            }
            break;
        case SET_MESH:
            mesh_count = 0;
            if (c[1] < buffer_count && buffers[c[1]] && c[2] < buffer_count && buffers[c[2]]) {
                wgpuRenderPassEncoderSetVertexBuffer(pass, 0, buffers[c[1]], 0, WGPU_WHOLE_SIZE);
                wgpuRenderPassEncoderSetIndexBuffer(pass, buffers[c[2]], WGPUIndexFormat_Uint32, 0, WGPU_WHOLE_SIZE);
                mesh_count = c[3];
            }
            break;
        case SET_TILE:
            mesh_count = 0;
            if (c[1] < buffer_count && buffers[c[1]]) {
                wgpuRenderPassEncoderSetVertexBuffer(pass, 0, buffers[c[1]], c[2], c[3]);
            }
            break;
        case SET_TILE_INDICES:
            if (c[1] < buffer_count && buffers[c[1]]) {
                wgpuRenderPassEncoderSetIndexBuffer(pass, buffers[c[1]], WGPUIndexFormat_Uint16, 0, WGPU_WHOLE_SIZE);
                mesh_count = c[2];
            }
            break;
        case SET_HULL:
            // An outline's smoothed normals; a mesh with none on the device draws no hull.
            if (c[1] < buffer_count && buffers[c[1]]) {
                wgpuRenderPassEncoderSetVertexBuffer(pass, 2, buffers[c[1]], 0, WGPU_WHOLE_SIZE);
            } else {
                mesh_count = 0;
            }
            break;
        case SET_PAINT:
            if (c[1] < group_count && groups[c[1]]) wgpuRenderPassEncoderSetBindGroup(pass, 1, groups[c[1]], 0, NULL);
            break;
        case DRAW_MESH:
            if (!unbuilt && mesh_count && instance_buffer < buffer_count && buffers[instance_buffer]) {
                wgpuRenderPassEncoderSetVertexBuffer(pass, 1, buffers[instance_buffer], (uint64_t)c[1] * 128, WGPU_WHOLE_SIZE);
                wgpuRenderPassEncoderDrawIndexedIndirect(pass, indirect_buffer, argument);
            }
            argument += 5 * sizeof(uint32_t);
            break;
        case SET_VIEWPORT:
            // A square of the target: its corner (x, y packed in one), and its side.
            wgpuRenderPassEncoderSetViewport(pass, (float)(c[1] & 0xffff), (float)(c[1] >> 16), (float)c[2], (float)c[2], 0.0f, 1.0f);
            break;
#ifdef FROST_MASKS
        case SET_STENCIL:
            wgpuRenderPassEncoderSetStencilReference(pass, c[1]);
            break;
#endif
        case SET_SCISSOR:
            // A rectangle of the target: its corner (x, y packed in one), and its width
            // and height (packed the same way).
            wgpuRenderPassEncoderSetScissorRect(pass, c[1] & 0xffff, c[1] >> 16, c[2] & 0xffff, c[2] >> 16);
            break;
        }
    }
    wgpuRenderPassEncoderEnd(pass);
    wgpuRenderPassEncoderRelease(pass);
}

// Sends the frame's passes to the device and lets go of the canvas texture. The browser
// shows the frame when its frame callback returns, so there is no call to present.
void frost_webgpu_submit(void) {
    frame_shown = frame_view && !frame_missing;
    shown_once |= frame_shown;
    indirect_cursor = 0;
    cull_cursor = 0;
    cull_target = UINT32_MAX;
    if (encoder) {
        WGPUCommandBuffer commands = wgpuCommandEncoderFinish(encoder, NULL);
        wgpuQueueSubmit(queue, 1, &commands);
        wgpuCommandBufferRelease(commands);
        wgpuCommandEncoderRelease(encoder);
        encoder = NULL;
    }
    if (frame_view) {
        wgpuTextureViewRelease(frame_view);
        wgpuTextureRelease(frame_texture);
        frame_view = NULL;
        frame_texture = NULL;
    }
}
