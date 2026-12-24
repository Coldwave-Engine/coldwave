// A module made, and what the browser says of one it refuses. It answers beside the page,
// after createShaderModule returned a module that draws nothing: with the game's own file and
// its line there, from the module's last line (`//whose:LINES FILE|LINES FILE|`, whose.rs),
// or not asked for a module that is all the engine's, which the engine's tests compile.

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// A module made, by its text's length and two hashes of it (FNV-1a from two starts).
typedef struct {
    size_t len;
    uint64_t hash[2];
    WGPUShaderModule module;
    // Its text until it is made, when a pipeline of it is first built; a game's own until the
    // browser answered of it (`told`).
    char *wgsl;
    const char *label;
    int plain; // whether the browser refused it, and `module` is the plain one in its place
} Compiled;
static Compiled *compiled;
static size_t compiled_count, compiled_made; // how many are kept, how many of them made

// The engine's own functions (`whose::plain`) which a refused module has in place of the
// game's, of a material on meshes, an effect and a material on sprites: each after the line
// its refusal ends on. Given to `frost_webgpu_open`.
static char *plains[3];

static const char *plain_of(uint32_t number) {
    const char *label = compiled[number - 1].label;
    return plains[!strcmp(label, "frost effect") ? 1 : !strcmp(label, "frost sprite") ? 2 : 0];
}

static void unsaid(WGPUPopErrorScopeStatus status, WGPUErrorType type, WGPUStringView message, void *unused, void *unused_too) {
    (void)status, (void)type, (void)message, (void)unused, (void)unused_too;
}

static WGPUShaderModule made_of(const char *wgsl, size_t wgsl_len, const char *label) {
    WGPUShaderSourceWGSL source = WGPU_SHADER_SOURCE_WGSL_INIT;
    source.code = (WGPUStringView){wgsl, wgsl_len};
    WGPUShaderModuleDescriptor shader_d = WGPU_SHADER_MODULE_DESCRIPTOR_INIT;
    shader_d.nextInChain = &source.chain;
    shader_d.label = text(label);
    return wgpuDeviceCreateShaderModule(device, &shader_d);
}

// Puts the plain module in place of a refused one whose first `lines` lines are the game's (a
// material lit by the engine's light), and has what was refused with it built again.
static void draw_plain(uint32_t number, unsigned long lines) {
    Compiled *c = &compiled[number - 1];
    char *rest = c->wgsl, *made = NULL;
    while (lines-- && rest) rest = strchr(rest, '\n') ? strchr(rest, '\n') + 1 : NULL;
    char *light = rest ? strstr(rest, "const LIGHT: bool = true;") : NULL;
    if (light) memcpy(light + strlen("const LIGHT: bool = "), "1==2", 4); // `false`, in its room
    const char *plain = plain_of(number);
    if (rest && plain) asprintf(&made, "%s%s", strchr(plain, '\n') + 1, rest);
    if (!made) return;
    wgpuShaderModuleRelease(c->module);
    c->module = made_of(made, strlen(made), c->label);
    c->plain = 1;
    free(made);
    build_again(number);
}

// Prints the first thing the browser refuses in the module kept as `number_p`, of `whose_p`'s
// files, and has it drawn plain. A material is several modules (its shadow's, its
// prepass's), which it refuses in the same words: once.
static void told(WGPUCompilationInfoRequestStatus status, const WGPUCompilationInfo *info, void *whose_p, void *number_p) {
    static uint64_t said_before[16];
    static unsigned said_count;
    uint32_t number = (uint32_t)(uintptr_t)number_p;
    char *part = whose_p;
    const WGPUCompilationMessage *said = NULL;
    for (size_t i = 0; status == WGPUCompilationInfoRequestStatus_Success && !said && i < info->messageCount; i++) {
        if (info->messages[i].type == WGPUCompilationMessageType_Error) said = &info->messages[i];
    }
    if (said) {
        unsigned long line = (unsigned long)said->lineNum;
        size_t length = said->message.length == WGPU_STRLEN ? strlen(said->message.data) : said->message.length;
        const char *end = memchr(said->message.data, '\n', length);
        if (end) length = (size_t)(end - said->message.data);
        char now[512], at[256] = "the engine's part of a shader of the game's";
        unsigned long own = 0;
        for (char *each = part; *each; each += strcspn(each, "|") + 1) own += strtoul(each, NULL, 10);
        const char *plain = plain_of(number);
        while (*part) {
            char *file;
            unsigned long lines = strtoul(part, &file, 10);
            size_t named = strcspn(++file, "|");
            if (line <= lines) {
                if (named) snprintf(at, sizeof at, "%.*s line %lu", (int)named, file, line);
                break;
            }
            line -= lines;
            part = file + named + 1;
        }
        snprintf(now, sizeof now, "the browser refused %s: %.*s%.*s", at, (int)length, said->message.data,
                 plain ? (int)strcspn(plain, "\n") : 0, plain ? plain : "");
        // A name of the game's as its maker wrote it (`own.rs`).
        for (char *mark; (mark = strstr(now, "_ofgame"));) memmove(mark, mark + 7, strlen(mark + 7) + 1);
        uint64_t hash = 0xcbf29ce484222325ull;
        for (char *c = now; *c; c++) hash = (hash ^ (uint8_t)*c) * 0x100000001b3ull;
        int again = 0;
        for (unsigned i = 0; i < 16; i++) again |= said_before[i] == hash;
        if (!again) {
            said_before[said_count++ % 16] = hash;
            fprintf(stderr, "%s\n", now);
        }
        draw_plain(number, own);
    }
    free(compiled[number - 1].wgsl);
    compiled[number - 1].wgsl = NULL;
    free(whose_p);
}

// Keeps `wgsl` to make a module of, and gives its number from 1 on: the one kept for the
// same text before, or a new one; 0 with no room. Many pipelines are one text with other
// settings (which faces, by coverage, into which format).
static uint32_t keep(const char *wgsl, size_t wgsl_len, const char *label) {
    uint64_t hash[2] = {0xcbf29ce484222325ull, 0x84222325cbf29ce4ull};
    for (size_t i = 0; i < wgsl_len; i++) {
        hash[0] = (hash[0] ^ (uint8_t)wgsl[i]) * 0x100000001b3ull;
        hash[1] = (hash[1] ^ (uint8_t)wgsl[i]) * 0x100000001b3ull;
    }
    for (size_t i = 0; i < compiled_count; i++) {
        if (compiled[i].len == wgsl_len && compiled[i].hash[0] == hash[0] && compiled[i].hash[1] == hash[1]) return (uint32_t)(i + 1);
    }
    char *kept = strndup(wgsl, wgsl_len);
    Compiled *grown = kept ? realloc(compiled, (compiled_count + 1) * sizeof(Compiled)) : NULL;
    if (!grown) { free(kept); return 0; }
    compiled = grown;
    compiled[compiled_count++] = (Compiled){wgsl_len, {hash[0], hash[1]}, NULL, kept, label, 0};
    return (uint32_t)compiled_count;
}

// The module kept as `number`, made now when nothing was built of it before.
static WGPUShaderModule module_of(uint32_t number) {
    if (!number) return NULL;
    Compiled *c = &compiled[number - 1];
    if (c->module || !c->wgsl) return c->module;
    size_t last = c->len;
    while (last > 0 && c->wgsl[last - 1] != '\n') last--;
    int games = c->len - last > 8 && !memcmp(c->wgsl + last, "//whose:", 8);
    // What is refused of a game's is `told`'s to say, and not the device's again.
    if (games) wgpuDevicePushErrorScope(device, WGPUErrorFilter_Validation);
    c->module = made_of(c->wgsl, c->len, c->label);
    if (games) {
        WGPUPopErrorScopeCallbackInfo said = WGPU_POP_ERROR_SCOPE_CALLBACK_INFO_INIT;
        said.mode = WGPUCallbackMode_AllowSpontaneous;
        said.callback = unsaid;
        wgpuDevicePopErrorScope(device, said);
    }
    if (c->module && games) {
        WGPUCompilationInfoCallbackInfo info = WGPU_COMPILATION_INFO_CALLBACK_INFO_INIT;
        info.mode = WGPUCallbackMode_AllowSpontaneous;
        info.callback = told;
        info.userdata1 = strndup(c->wgsl + last + 8, c->len - last - 8);
        info.userdata2 = (void *)(uintptr_t)number;
        if (info.userdata1) {
            compiled_made++;
            wgpuShaderModuleGetCompilationInfo(c->module, info);
            return c->module;
        }
    }
    free(c->wgsl);
    c->wgsl = NULL;
    compiled_made++;
    return c->module;
}

static int is_plain(uint32_t number) {
    return number && compiled[number - 1].plain;
}

// How many modules were made.
static size_t modules_made(void) {
    return compiled_made;
}

// The module of `wgsl`, made now, the caller's to release.
static WGPUShaderModule compile(const char *wgsl, size_t wgsl_len, const char *label) {
    WGPUShaderModule module = module_of(keep(wgsl, wgsl_len, label));
    if (module) wgpuShaderModuleAddRef(module);
    return module;
}
