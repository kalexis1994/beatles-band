#pragma once
// This adapter runs on the render thread. Only the age table crosses the ABI.
_Static_assert(MAX_SURFACES == 64, "Review the Rust target usage table");
extern u32 band_idle_target(const u32 (*used)[MAX_SURFACES], u64 pinned, u32 frame, u32 retained);

static u32 band_color_slot(void) {
    if (g.n_surfaces < MAX_SURFACES) return g.n_surfaces;
    u64 pinned = 0;
    for (u32 b = 0; b < 8; ++b) {
        const display_buffer_t *display = &g.display_buffers[b];
        if (!display->valid) continue;
        for (u32 i = 0; i < MAX_SURFACES; ++i) {
            const surface_t *surface = &g.surfaces[i];
            if (display->resolve_src == (int)i + 1 ||
                (surface->location == display->location && surface->offset == display->offset))
                pinned |= (u64)1 << i;
        }
    }
    return band_idle_target(&g.color_used, pinned, g_ld_frames, g.retained_frames);
}

static void band_replace_color(u32 slot, ID3D12Resource *replacement) {
    surface_t *surface = &g.surfaces[slot];
    if (surface->tex) {
        retire_texture(surface->tex);
        if (surface->fb_tex) retire_texture(surface->fb_tex);
        for (u32 i = 0; i < LD_SWIN_PER; ++i)
            if (surface->swin[i].tex) retire_texture(surface->swin[i].tex);
        if (g.light[slot]) retire_texture(g.light[slot]);
        g.light[slot] = NULL;
        g.light_valid[slot] = 0;
        if (PS3_LOG_FIRST(g.recycled_colors, 8))
            fprintf(stderr, "[surfaces] recycled color=%u idle_frames=%u\n",
                    slot, g_ld_frames - g.color_used[slot]);
    }
    memset(surface, 0, sizeof *surface);
    surface->tex = replacement;
    g.color_used[slot] = g_ld_frames;
}

static void band_replace_depth(u32 slot, ID3D12Resource *replacement) {
    zdepth_t *depth = &g.zdepths[slot];
    if (depth->tex) retire_texture(depth->tex);
    if (depth->snapshot) retire_texture(depth->snapshot);
    memset(depth, 0, sizeof *depth);
    depth->tex = replacement;
    g.depth_used[slot] = g_ld_frames;
}
