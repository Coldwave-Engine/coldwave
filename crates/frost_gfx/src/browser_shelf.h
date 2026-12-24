// Pictures and their shelves (shelf.rs says what a shelf is): every picture is a layer of a
// 2D array texture of its class, one for meshes alone on a shelf of its own of one layer.
// Included by browser.c, where the tables it reads are.
//
// WebGPU has a 2D view of one layer of an array, so a mesh's paint, a material's picture
// and a cookie read a picture through such a view, made when it is bound (`picture_view`),
// and nothing is copied.

// A shelf: its texture, its layers as an array and them bound for quads (clamping,
// repeating), its class (width, height, texels,
// levels, linear), its layers, which of them are taken and how many.
#ifdef FROST_NORMALS2D
// A program with 2D normal maps keys a shelf by whether it holds pairs too (shelf.rs's
// `Class::paired`): a picture at an even layer and its normal map at the next.
#define KEY_WORDS 6
#else
#define KEY_WORDS 5
#endif
typedef struct {
    WGPUTexture texture;
    WGPUTextureView view;
    WGPUBindGroup groups[2];
    uint32_t key[KEY_WORDS];
    uint32_t capacity, held;
    uint8_t *taken;
} Shelf;
static Shelf *shelves;
static uint32_t shelf_count;
// How many shelves a run of quads binds at once (shelf.rs's `SLOTS`).
#define SLOTS 8
// What quads bind as group 2: a shelf and its sampler, or for their twin that mixes shelves
// up to SLOTS of them, each with its sampler (each entry a bind names costs: only the twin
// binds more); and as group 1, a glass box's backdrop (browser_glass.h), the white pixel for
// every other quad.
static WGPUBindGroupLayout shelf_layout, mixing_layout, backdrop_layout;
static WGPUBindGroup white_backdrop;
// The samplers a picture is read by: nearest and linear, each clamping and repeating.
static WGPUSampler shelf_samplers[4];
// Each set of shelves bound, by their numbers (0: none), clamping or repeating; and the
// shelves of the set a quads' command names before it is bound (SET_SHELVES).
typedef struct {
    uint32_t key[SLOTS + 1];
    WGPUBindGroup group;
} Set;
static Set *shelf_sets;
static uint32_t shelf_set_count;
static uint32_t shelves_asked[SLOTS];

static WGPUSampler picture_sampler(int linear, int repeat) {
    WGPUSamplerDescriptor sampler_d = WGPU_SAMPLER_DESCRIPTOR_INIT;
    sampler_d.magFilter = linear ? WGPUFilterMode_Linear : WGPUFilterMode_Nearest;
    sampler_d.minFilter = sampler_d.magFilter;
    sampler_d.mipmapFilter = linear ? WGPUMipmapFilterMode_Linear : WGPUMipmapFilterMode_Nearest;
    sampler_d.addressModeU = repeat ? WGPUAddressMode_Repeat : WGPUAddressMode_ClampToEdge;
    sampler_d.addressModeV = sampler_d.addressModeU;
    return wgpuDeviceCreateSampler(device, &sampler_d);
}

// `view` bound through `layout`, with `sampler` when there is one.
static WGPUBindGroup bound_picture(WGPUBindGroupLayout layout, WGPUTextureView view, WGPUSampler sampler) {
    WGPUBindGroupEntry bound[2] = {WGPU_BIND_GROUP_ENTRY_INIT, WGPU_BIND_GROUP_ENTRY_INIT};
    bound[0].binding = 0;
    bound[0].textureView = view;
    bound[1].binding = 1;
    bound[1].sampler = sampler;
    WGPUBindGroupDescriptor d = WGPU_BIND_GROUP_DESCRIPTOR_INIT;
    d.layout = layout;
    d.entryCount = sampler ? 2 : 1;
    d.entries = bound;
    return wgpuDeviceCreateBindGroup(device, &d);
}

// Makes the layouts quads bind pictures through.
static void open_shelves(void) {
    WGPUBindGroupLayoutEntry entries[2] = {WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT, WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT};
    entries[0].binding = 0;
    entries[0].visibility = WGPUShaderStage_Fragment;
    entries[0].texture.sampleType = WGPUTextureSampleType_Float;
    entries[0].texture.viewDimension = WGPUTextureViewDimension_2D;
    WGPUBindGroupLayoutDescriptor layout_d = WGPU_BIND_GROUP_LAYOUT_DESCRIPTOR_INIT;
    layout_d.entryCount = 1;
    layout_d.entries = entries;
    backdrop_layout = wgpuDeviceCreateBindGroupLayout(device, &layout_d);
    entries[0].texture.viewDimension = WGPUTextureViewDimension_2DArray;
    entries[1].binding = 1;
    entries[1].visibility = WGPUShaderStage_Fragment;
    entries[1].sampler.type = WGPUSamplerBindingType_Filtering;
    WGPUBindGroupLayoutEntry slots[2 * SLOTS];
    for (uint32_t i = 0; i < 2 * SLOTS; i++) slots[i] = entries[i % 2], slots[i].binding = i;
    layout_d.entryCount = 2;
    shelf_layout = wgpuDeviceCreateBindGroupLayout(device, &layout_d);
    layout_d.entryCount = 2 * SLOTS;
    layout_d.entries = slots;
    mixing_layout = wgpuDeviceCreateBindGroupLayout(device, &layout_d);
    for (int i = 0; i < 4; i++) shelf_samplers[i] = picture_sampler(i >> 1, i & 1);
}

// A picture's texture: its shelf's.
static WGPUTexture picture_texture(uint32_t at) {
    return pictures[at].shelf ? shelves[pictures[at].shelf - 1].texture : NULL;
}

// A picture as a 2D texture view: its layer of its shelf, from its level down.
static WGPUTextureView picture_view(uint32_t at) {
    WGPUTextureViewDescriptor d = WGPU_TEXTURE_VIEW_DESCRIPTOR_INIT;
    d.dimension = WGPUTextureViewDimension_2D;
    d.baseArrayLayer = pictures[at].layer;
    d.arrayLayerCount = 1;
    d.baseMipLevel = pictures[at].level;
    return wgpuTextureCreateView(picture_texture(at), &d);
}

// A free layer for a picture of class `key`: on a shelf of it, or on a new one with room
// for `room` and twice a full one of its class (within 64 KiB), at most the device's most
// (shelf.rs: nothing is copied); with `room` 0, a shelf of its own of one layer (a mesh's
// picture), whose texture has the `more` uses too. Returns the shelf's number plus one, or 0.
static uint32_t shelf_layer(const uint32_t *key, uint32_t room, WGPUTextureUsage more, uint32_t *layer) {
    WGPULimits limits = WGPU_LIMITS_INIT;
    wgpuDeviceGetLimits(device, &limits);
    for (uint32_t i = 0; room && i < shelf_count; i++) {
        Shelf *s = &shelves[i];
        if (!s->texture || memcmp(s->key, key, sizeof s->key)) continue;
        // Twice the full one, as far as 64 KiB of first levels go (shelf.rs's `capacity`).
        uint32_t bytes = key[2] ? ((key[0] + 3) & ~3u) * ((key[1] + 3) & ~3u) : key[0] * key[1] * 4;
        uint32_t twice = s->capacity * 2, spare = 65536 / bytes ? 65536 / bytes : 1;
        if (twice > spare) twice = spare;
        if (room < twice) room = twice;
#ifdef FROST_NORMALS2D
        // A shelf of pairs gives an even layer whose next is free too; the normal map takes it.
        for (uint32_t l = 0; key[5] && l + 1 < s->capacity; l += 2) {
            if (!s->taken[l] && !s->taken[l + 1]) return s->taken[l] = 1, s->held++, *layer = l, i + 1;
        }
        if (key[5]) continue;
#endif
        for (uint32_t l = 0; l < s->capacity; l++) {
            if (!s->taken[l]) return s->taken[l] = 1, s->held++, *layer = l, i + 1;
        }
    }
#ifdef FROST_NORMALS2D
    if (key[5]) room = (room + 1) & ~1u;
#endif
    Shelf made = {0};
    memcpy(made.key, key, sizeof made.key);
    made.capacity = !room ? 1 : room < limits.maxTextureArrayLayers ? room : limits.maxTextureArrayLayers;
    made.taken = calloc(made.capacity, 1);
    if (!made.taken) return 0;
    WGPUTextureDescriptor texture_d = WGPU_TEXTURE_DESCRIPTOR_INIT;
    texture_d.label = text("frost shelf");
    texture_d.size = (WGPUExtent3D){key[0], key[1], made.capacity};
    texture_d.format = texel_kinds[key[2]].format;
    texture_d.usage = WGPUTextureUsage_TextureBinding | WGPUTextureUsage_CopyDst | more;
    texture_d.mipLevelCount = key[3];
    made.texture = wgpuDeviceCreateTexture(device, &texture_d);
    WGPUTextureViewDescriptor view_d = WGPU_TEXTURE_VIEW_DESCRIPTOR_INIT;
    view_d.dimension = WGPUTextureViewDimension_2DArray;
    made.view = wgpuTextureCreateView(made.texture, &view_d);
    for (int repeat = 0; repeat < 2; repeat++) {
        made.groups[repeat] = bound_picture(shelf_layout, made.view, shelf_samplers[key[4] * 2 + repeat]);
    }
    uint32_t slot = 0;
    while (slot < shelf_count && shelves[slot].texture) slot++;
    if (slot == shelf_count) {
        Shelf *more = realloc(shelves, (shelf_count + 1) * sizeof(Shelf));
        if (!more) return 0;
        shelves = more;
        shelf_count++;
    }
    made.taken[0] = 1, made.held = 1;
    shelves[slot] = made;
    *layer = 0;
    return slot + 1;
}

#ifdef FROST_NORMALS2D
// The shelf (its number plus one; 0: none) and layer of the last picture put with a normal
// map to follow it.
static uint32_t paired_shelf, paired_layer;
#endif

// An empty slot of the pictures' table, or 0 when there is no memory for one.
static uint32_t picture_slot(void) {
    uint32_t slot = 1;
    while (slot < picture_count && pictures[slot].shelf) slot++;
    if (slot < picture_count) return slot;
    uint32_t grown = picture_count ? picture_count * 2 : 16;
    Picture *more = realloc(pictures, grown * sizeof(Picture));
    if (!more) return 0;
    for (uint32_t i = picture_count; i < grown; i++) more[i] = (Picture){0};
    pictures = more;
    picture_count = grown;
    return slot;
}

// Puts a picture on the device: `of` is its width and height, and how many layers a new
// shelf of its class has room for (0: a shelf of its own, for meshes); `levels` of its
// levels one after another (each half the last, down to the side of 1), sampled with the
// nearest pixel or, with `linear`, blended. Writes the picture's layer into `of[3]` and its
// shelf's number into `of[4]`. Returns its number, never 0, or 0 when there is no memory
// for the table.
uint32_t frost_webgpu_image(uint32_t *of, uint32_t levels, int texels, const void *pixels, int linear) {
    uint32_t slot = picture_slot();
    if (!slot) return 0;
#ifdef FROST_NORMALS2D
    // Bit 31 of the room: a picture with a normal map, on an even layer of a shelf of pairs;
    // bit 30: that normal map, on the layer after the picture put last (browser_images.rs).
    uint32_t pair = of[2] >> 30;
    const uint32_t key[KEY_WORDS] = {of[0], of[1], (uint32_t)texels, levels, (uint32_t)linear, pair != 0};
    Picture made = {0};
    if (pair == 1) {
        if (!paired_shelf) return 0;
        made.shelf = paired_shelf, made.layer = paired_layer + 1, paired_shelf = 0;
        shelves[made.shelf - 1].taken[made.layer] = 1, shelves[made.shelf - 1].held++;
    } else {
        made.shelf = shelf_layer(key, of[2] & 0x3fffffffu, 0, &made.layer);
        if (!made.shelf) return 0;
        paired_shelf = pair ? made.shelf : 0, paired_layer = made.layer;
    }
#else
    const uint32_t key[5] = {of[0], of[1], (uint32_t)texels, levels, (uint32_t)linear};
    Picture made = {0};
    made.shelf = shelf_layer(key, of[2], 0, &made.layer);
    if (!made.shelf) return 0;
#endif
    const uint8_t *level = pixels;
    for (uint32_t at = 0; at < levels; at++) {
        // A level's size in whole blocks: a block's row holds four rows of pixels, so its
        // bytes are as many as one of RGBA.
        uint32_t w = key[0] >> at ? key[0] >> at : 1, h = key[1] >> at ? key[1] >> at : 1;
        if (texels) w = (w + 3) & ~3u, h = (h + 3) & ~3u;
        uint32_t rows_written = texels ? h / 4 : h;
        size_t bytes = (size_t)w * 4 * rows_written;
        WGPUTexelCopyTextureInfo to = WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;
        to.texture = shelves[made.shelf - 1].texture;
        to.mipLevel = at;
        to.origin.z = made.layer;
        WGPUTexelCopyBufferLayout rows = WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;
        rows.bytesPerRow = w * 4;
        rows.rowsPerImage = rows_written;
        WGPUExtent3D size = {w, h, 1};
        wgpuQueueWriteTexture(queue, &to, level, bytes, &rows, &size);
        level += bytes;
    }
    pictures[slot] = made;
    of[3] = made.layer;
    of[4] = made.shelf;
    return slot;
}

// The mesh's picture `picture` once more, seen from its level `level` down (its last, for one
// it has not): the same texture. Returns its number, or 0 when there is no memory for it.
uint32_t frost_webgpu_image_from(uint32_t picture, uint32_t level) {
    if (picture == 0 || picture >= picture_count || !pictures[picture].shelf) return 0;
    uint32_t slot = picture_slot();
    if (!slot) return 0;
    Shelf *s = &shelves[pictures[picture].shelf - 1];
    s->held++;
    pictures[slot] = pictures[picture];
    pictures[slot].level = level < s->key[3] ? level : s->key[3] - 1;
    return slot;
}

// Frees a picture's layer; a shelf with no picture left is freed. Its number may be given
// out again.
void frost_webgpu_image_free(uint32_t picture) {
    if (picture == 0 || picture >= picture_count || !pictures[picture].shelf) return;
    Picture *p = &pictures[picture];
    Shelf *s = &shelves[p->shelf - 1];
    s->taken[p->layer] = 0;
    if (!--s->held) {
        // The sets it is in go with it, and their hold on its texture.
        uint32_t number = p->shelf, kept = 0;
        for (uint32_t i = 0; i < shelf_set_count; i++) {
            int in = 0;
            for (int j = 0; j < SLOTS; j++) in |= shelf_sets[i].key[j] == number;
            if (in) wgpuBindGroupRelease(shelf_sets[i].group); else shelf_sets[kept++] = shelf_sets[i];
        }
        shelf_set_count = kept;
        for (int i = 0; i < 2; i++) wgpuBindGroupRelease(s->groups[i]);
        wgpuTextureViewRelease(s->view);
        wgpuTextureRelease(s->texture);
        free(s->taken);
        *s = (Shelf){0};
    }
    *p = (Picture){0};
}

// Binds picture `at` as group 2 of the quads (its shelf; the white pixel's for none) or,
// with `cookie`, as a light's cookie, group 2 of the meshes, clamped or `repeat`ing.
static void bind_picture(WGPURenderPassEncoder pass, uint32_t at, int repeat, int cookie) {
    if (at >= picture_count || !pictures[at].shelf) at = 0;
    Shelf *s = &shelves[pictures[at].shelf - 1];
#ifdef FROST_3D
    if (cookie) {
        // Made for the bind and let go of at once (the pass keeps what it was given).
        WGPUTextureView view = picture_view(at);
        WGPUBindGroup group = bound_picture(image_layout, view, shelf_samplers[s->key[4] * 2 + repeat]);
        wgpuRenderPassEncoderSetBindGroup(pass, 2, group, 0, NULL);
        wgpuBindGroupRelease(group);
        wgpuTextureViewRelease(view);
        return;
    }
#endif
    (void)cookie;
    wgpuRenderPassEncoderSetBindGroup(pass, 2, s->groups[repeat], 0, NULL);
}

// Binds the shelves `shelves_asked` (their numbers; 0: the white pixel's) as group 2 of the
// quads' twin, clamped or `repeat`ing: each slot its shelf's layers and the sampler of its class's
// filter. Made the first time the set is bound and kept while its shelves are.
static void bind_shelves(WGPURenderPassEncoder pass, int repeat) {
    uint32_t key[SLOTS + 1];
    for (int i = 0; i < SLOTS; i++) {
        uint32_t n = shelves_asked[i];
        key[i] = n && n <= shelf_count && shelves[n - 1].texture ? n : pictures[0].shelf;
    }
    key[SLOTS] = (uint32_t)repeat;
    for (uint32_t i = 0; i < shelf_set_count; i++) {
        if (!memcmp(shelf_sets[i].key, key, sizeof key)) {
            wgpuRenderPassEncoderSetBindGroup(pass, 2, shelf_sets[i].group, 0, NULL);
            return;
        }
    }
    Set *more = realloc(shelf_sets, (shelf_set_count + 1) * sizeof(Set));
    if (!more) return;
    shelf_sets = more;
    WGPUBindGroupEntry bound[2 * SLOTS];
    for (uint32_t i = 0; i < 2 * SLOTS; i++) {
        Shelf *s = &shelves[key[i / 2] - 1];
        bound[i] = (WGPUBindGroupEntry)WGPU_BIND_GROUP_ENTRY_INIT;
        bound[i].binding = i;
        if (i % 2) bound[i].sampler = shelf_samplers[s->key[4] * 2 + repeat]; else bound[i].textureView = s->view;
    }
    WGPUBindGroupDescriptor d = WGPU_BIND_GROUP_DESCRIPTOR_INIT;
    d.layout = mixing_layout;
    d.entryCount = 2 * SLOTS;
    d.entries = bound;
    Set made;
    memcpy(made.key, key, sizeof key);
    made.group = wgpuDeviceCreateBindGroup(device, &d);
    shelf_sets[shelf_set_count++] = made;
    wgpuRenderPassEncoderSetBindGroup(pass, 2, made.group, 0, NULL);
}
