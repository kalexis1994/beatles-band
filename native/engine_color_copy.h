#pragma once
#include "color_copy.h"

static int band_matches_color_tile(const eng_surface *surface, u32 base, BandColorCopy copy) {
    return surface->offset == base && surface->pitch == copy.pitch_bytes &&
           surface->fmt == RSX_BE_FMT_R8G8B8A8 && surface->aa_grid == 0x101 &&
           surface->w == copy.width && surface->h == copy.height;
}

// Saving a frame creates a normal engine surface for its auxiliary tile.
// The engine then owns its lifetime, feedback snapshots and deferred reads
// into guest memory, including when the next operation is not a restore.
int band_engine_copy_color(BandColorCopy copy) {
    if (!g.ready || !copy.pitch_bytes) return 0;
    for (unsigned i = 0; i < 8; ++i) {
        const eng_display_buffer *d = &g.display_buffers[i];
        if (d->valid && d->location == RSX_LOCATION_LOCAL && d->pitch == copy.pitch_bytes &&
            (d->offset == copy.source_base || d->offset == copy.destination_base)) {
            copy.width = d->width;
            copy.height = d->height;
            break;
        }
    }
    if (!band_can_copy_color(copy)) return 0;

    u32 xb, y;
    const u32 source = eng_surface_at(RSX_LOCATION_LOCAL, copy.source_base, copy.pitch_bytes, &xb, &y);
    if (source == ENG_INVALID || !g.surfaces[source].color_serial ||
        !band_matches_color_tile(&g.surfaces[source], copy.source_base, copy)) return 0;
    eng_surface *src = &g.surfaces[source];
    u32 target = eng_surface_at(RSX_LOCATION_LOCAL, copy.destination_base, copy.pitch_bytes, &xb, &y);
    if (target == ENG_INVALID) {
        // Never evict an unrelated target or replace an incompatible view.
        if (copy.offset_bytes || g.n_surfaces >= ENG_MAX_SURFACES) return 0;
        for (u32 i = 0; i < g.n_surfaces; ++i)
            if (g.surfaces[i].location == RSX_LOCATION_LOCAL &&
                g.surfaces[i].offset == copy.destination_base) return 0;
        target = eng_surface_get(RSX_LOCATION_LOCAL, copy.destination_base, copy.width, copy.height,
                                 src->fmt, copy.pitch_bytes, src->aa_grid);
        // As in eng_current_target_set, the caller supplies the guest row
        // stride after allocation. Later rectangles resolve through it.
        if (target != ENG_INVALID) g.surfaces[target].pitch = copy.pitch_bytes;
    }
    if (target == ENG_INVALID) return 0;
    eng_surface *dst = &g.surfaces[target];
    if (!band_matches_color_tile(dst, copy.destination_base, copy) ||
        !band_vk_copy_color(src->handle, dst->handle, copy)) return 0;

    src->last_use = dst->last_use = g.frames;
    dst->feedback_pass = 0;
    eng_surfaces_wrote(&target, 1);
    return 1;
}
