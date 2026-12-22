// Pipelines built beside the page. A graph asks for every pipeline it can draw with when
// it is made ready, two hundred and more for a 3D game, and building one is a compile of
// a tenth of a second or more on a machine that has not built it before. Asked of the
// browser one after another (createRenderPipeline), the browser's GPU process built them
// in that order while no page of it drew a frame: a 3D game froze the browser for 6 to
// 20 s before its first picture.
//
// So a pipeline asked for is kept as what builds it, and built by the browser beside the
// page (createRenderPipelineAsync), on its own threads, many at once: first those a frame
// draws with, as a pass asks for them, then the rest, a few at a time once a picture was
// shown, so they are built before they can be needed. A frame that draws with one not
// built yet draws nothing into the canvas, which keeps the last picture, and says it was
// not shown (frost_webgpu_shown): the first picture is the first frame whose pipelines
// are all built. Nothing of the game is changed by it. A pipeline the browser refuses
// draws nothing, as one refused always did, and the browser's words are printed.
// Included where the pipelines' table is.

#include <stdio.h>

// What builds a pipeline: its kind's function in browser.c and what it is called with.
enum { QUADS, EFFECT, MESH, SKY, SPRITE };
typedef struct {
    uint8_t kind;
    uint8_t half;
    // QUADS: shapes. EFFECT: over; its own pictures when `pictured`. SPRITE: a material's own pictures when `pictured`. MESH: depth, ground, adds, coverage; shadow when
    // `shadow`, with a group of the material's own pictures when `pictured` (with baked
    // light, its second bit: over the view of a game with it). SKY: that view when `pictured`.
    int a, b, c, d;
    uint8_t shadow, pictured;
    uint32_t samples, faces;
    WGPUShaderModule module;
} Recipe;

// Each twin's state: none for a twin the pipeline does not have (the canvas's, for one
// that never draws 8-bit colour), then asked, building, built, or refused.
enum { NONE, ASKED, BUILDING, BUILT, REFUSED };
#define FOR_CANVAS 0
#define FOR_TARGET 1
typedef struct {
    WGPURenderPipeline canvas;
    WGPURenderPipeline target;
    Recipe recipe;
    uint8_t state[2];
} Pipeline;
static Pipeline *pipelines;
static uint32_t pipeline_count;

// How many requests the browser has not answered; the next pipeline the warming looks
// at; whether a picture was shown, before which nothing is warmed that no frame asked for.
static uint32_t in_flight, warm_cursor;
static int shown_once;
// The frame being drawn: whether a pass met a pipeline not built, and whether the frame
// was shown, every pipeline of every pass built.
static int frame_missing, frame_shown;

// The most requests warming keeps open at once: the browser builds that many beside the
// game, which is playing.
#define WARMING 4

static void quad_pipeline(WGPUTextureFormat into, int shapes);
static void effect_pipeline(WGPUShaderModule module, WGPUTextureFormat into, int over, int pictured);
static void mesh_pipeline(WGPUShaderModule module, WGPUTextureFormat into, int depth, int ground, int adds, uint32_t samples, uint32_t faces, int coverage, int pictured);
static void sky_pipeline(WGPUShaderModule module, WGPUTextureFormat into, uint32_t samples);
static void sprite_pipeline(WGPUShaderModule module, WGPUTextureFormat into, int pictured);
#ifdef FROST_BAKED
// Whether the sky's pipeline being built is a game with baked light's (browser_baked.h).
static int sky_baked;
#endif

// The twin a request is for, read by `made` as a builder hands it its descriptor.
static struct {
    uint32_t slot;
    int twin;
} asking;

static void built(WGPUCreatePipelineAsyncStatus status, WGPURenderPipeline pipeline, WGPUStringView message, void *slot_p, void *twin_p) {
    uint32_t slot = (uint32_t)(uintptr_t)slot_p;
    int twin = (int)(uintptr_t)twin_p;
    in_flight--;
    if (slot >= pipeline_count) return;
    if (status == WGPUCreatePipelineAsyncStatus_Success && pipeline) {
        if (twin == FOR_CANVAS) pipelines[slot].canvas = pipeline;
        else pipelines[slot].target = pipeline;
        pipelines[slot].state[twin] = BUILT;
    } else {
        pipelines[slot].state[twin] = REFUSED;
        fprintf(stderr, "the browser refused a pipeline: %.*s\n", (int)(message.length == WGPU_STRLEN ? 0 : message.length), message.data ? message.data : "");
    }
}

// Asks the browser to build the pipeline `d` describes, for the twin being asked for: the
// pipeline is the request's answer (`built`).
static void made(const WGPURenderPipelineDescriptor *d) {
    WGPUCreateRenderPipelineAsyncCallbackInfo info = WGPU_CREATE_RENDER_PIPELINE_ASYNC_CALLBACK_INFO_INIT;
    info.mode = WGPUCallbackMode_AllowSpontaneous;
    info.callback = built;
    info.userdata1 = (void *)(uintptr_t)asking.slot;
    info.userdata2 = (void *)(uintptr_t)asking.twin;
    in_flight++;
    wgpuDeviceCreateRenderPipelineAsync(device, d, info);
}

// Has the browser begin building `twin` of pipeline `slot`, if it was only asked for.
static void begin(uint32_t slot, int twin) {
    Pipeline *p = &pipelines[slot];
    if (p->state[twin] != ASKED) return;
    p->state[twin] = BUILDING;
    const Recipe *r = &p->recipe;
    WGPUTextureFormat into = twin == FOR_CANVAS ? format : r->half ? WGPUTextureFormat_RGBA16Float : WGPUTextureFormat_RGBA8Unorm;
    if (r->shadow) into = WGPUTextureFormat_Undefined;
    asking.slot = slot;
    asking.twin = twin;
    switch (r->kind) {
    case QUADS: quad_pipeline(into, r->a); break;
    case EFFECT: effect_pipeline(r->module, into, r->a, r->pictured); break;
    case SPRITE: sprite_pipeline(r->module, into, r->pictured); break;
    case MESH: mesh_pipeline(r->module, into, r->a, r->b, r->c, r->samples, r->faces, r->d, r->pictured); break;
#ifdef FROST_BAKED
    case SKY: sky_baked = r->pictured; sky_pipeline(r->module, into, r->samples); break;
#else
    case SKY: sky_pipeline(r->module, into, r->samples); break;
#endif
    }
}

// Whether `twin` of pipeline `slot` can be drawn with: built, or refused or a twin the
// pipeline does not have, which draw nothing. Has it begun when it was only asked for.
static int ready(uint32_t slot, int twin) {
    if (slot >= pipeline_count) return 1;
    begin(slot, twin);
    uint8_t state = pipelines[slot].state[twin];
    return state == NONE || state >= BUILT;
}

// Puts what builds a pipeline in the table, its twins asked for and not begun; keeps its
// module. Returns its number, or UINT32_MAX with no room.
static uint32_t ask(Recipe recipe) {
    Pipeline *grown = realloc(pipelines, (pipeline_count + 1) * sizeof(Pipeline));
    if (!grown) return UINT32_MAX;
    pipelines = grown;
    if (recipe.module) wgpuShaderModuleAddRef(recipe.module);
    Pipeline *p = &pipelines[pipeline_count];
    *p = (Pipeline){NULL, NULL, recipe, {recipe.half || recipe.shadow ? NONE : ASKED, ASKED}};
    return pipeline_count++;
}

// Begins the pipelines no frame asked for yet, keeping WARMING requests open, once a
// picture was shown. A graph made ready later asks for more, and the cursor goes on to them.
static void warm(void) {
    if (!shown_once) return;
    while (in_flight < WARMING && warm_cursor < 2 * pipeline_count) {
        uint32_t slot = warm_cursor / 2;
        int twin = warm_cursor % 2;
        warm_cursor++;
        begin(slot, twin);
    }
}

// Whether the pass of `count` commands drawn into the canvas (`canvas`) or a target can
// draw every pipeline it sets; begins those it can not.
static int pass_ready(const uint32_t *commands, uint32_t count, int canvas) {
    int all = 1;
    for (uint32_t i = 0; i < count; i++) {
        if (commands[4 * i] == 1 /* SET_PIPELINE, in browser.c */ && !ready(commands[4 * i + 1], canvas ? FOR_CANVAS : FOR_TARGET)) all = 0;
    }
    return all;
}

// How many pipelines are built (or refused) for a target, and, in `asked`, how many were
// asked for.
uint32_t frost_webgpu_pipelines_ready(uint32_t *asked) {
    uint32_t done = 0;
    for (uint32_t i = 0; i < pipeline_count; i++) done += pipelines[i].state[FOR_TARGET] >= BUILT;
    *asked = pipeline_count;
    return done;
}

// Whether the last frame submitted was shown: drawn into the canvas, with every pipeline
// of every pass built.
int frost_webgpu_shown(void) {
    return frame_shown;
}
