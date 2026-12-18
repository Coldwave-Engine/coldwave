// Indexed indirect arguments take survivor counts from the WebGPU culling pass.
// First-instance is zero; the instance vertex slice supplies the base instead.
static WGPUBuffer indirect_buffer;
static uint64_t indirect_capacity, indirect_cursor;
static uint32_t *indirect_words;
static size_t indirect_words_capacity;

static uint64_t prepare_indirect(const uint32_t *commands, uint32_t count) {
    size_t words = 0;
    int culled = 0;
    for (uint32_t i = 0; i < count; ++i)
        if (commands[i * 4] == SET_MESH_INSTANCES && commands[i * 4 + 1] == cull_target) culled = 1;
    for (uint32_t i = 0; i < count; ++i)
        if (commands[i * 4] == DRAW_MESH) words += 5;
    if (!words) return indirect_cursor;
    if (words > indirect_words_capacity) {
        indirect_words_capacity = words * 2;
        indirect_words = realloc(indirect_words, indirect_words_capacity * sizeof(uint32_t));
        if (!indirect_words) abort();
    }
    uint32_t indices = 0;
    size_t at = 0;
    // Whether the draws that follow read the culled instances: a view model's do not, and
    // keep their own count (cull_arguments.wgsl).
    int from_culled = culled;
    for (uint32_t i = 0; i < count; ++i) {
        const uint32_t *c = commands + i * 4;
        if (c[0] == SET_MESH_INSTANCES) from_culled = culled && c[1] == cull_target;
        if (c[0] == SET_MESH) indices = c[3];
        if (c[0] == SET_TILE) indices = 0;
        if (c[0] == SET_TILE_INDICES) indices = c[2];
        if (c[0] == DRAW_MESH) {
            indirect_words[at++] = indices;
            indirect_words[at++] = c[2];
            indirect_words[at++] = 0;
            indirect_words[at++] = 0;
            indirect_words[at++] = culled ? (from_culled ? c[1] : 0xffffffffu) : 0;
        }
    }
    uint64_t bytes = words * sizeof(uint32_t);
    // WebGPU storage bindings require 256-byte alignment without optional limits.
    indirect_cursor = (indirect_cursor + 255) / 256 * 256;
    uint64_t end = indirect_cursor + bytes;
    if (end > indirect_capacity) {
        if (indirect_buffer) wgpuBufferRelease(indirect_buffer);
        indirect_capacity = end * 2;
        WGPUBufferDescriptor d = WGPU_BUFFER_DESCRIPTOR_INIT;
        d.label = text("frost indirect draws");
        d.size = indirect_capacity;
        d.usage = WGPUBufferUsage_Indirect | WGPUBufferUsage_CopyDst | WGPUBufferUsage_Storage;
        indirect_buffer = wgpuDeviceCreateBuffer(device, &d);
    }
    wgpuQueueWriteBuffer(queue, indirect_buffer, indirect_cursor, indirect_words, bytes);
    if (culled) count_indirect(indirect_buffer, indirect_cursor, bytes);
    uint64_t first = indirect_cursor;
    indirect_cursor = end;
    return first;
}
