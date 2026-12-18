// Glass (glass.rs): a target bound as group 1 of the quads, for a box of glass to read its
// backdrop. Included by browser.c, where the tables it reads are.

// Group 1 of the quads: a target, which a glass box reads by its texels (quad.wgsl's
// `frosted`). Returns its number in the table of bind groups, or UINT32_MAX for a target
// there is not.
uint32_t frost_webgpu_picture(uint32_t target) {
    if (target >= target_count || !targets[target].view) return UINT32_MAX;
    WGPUBindGroup group = bound_picture(backdrop_layout, targets[target].view, NULL);
    return put((void **)&groups, &group_count, &group, sizeof group);
}
