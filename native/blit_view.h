#pragma once
#include "cellGcmSys.h"

// Live Draw's copy path uses four-byte texels and locations local to one
// memory domain. Pass descriptors, never guest or GPU pointers, to Rust.
typedef struct BandSurface {
    uint64_t serial;
    uint32_t offset, pitch, width, height;
} BandSurface;
typedef struct BandView {
    int32_t slot;
    uint32_t x, y;
} BandView;
typedef struct BandExtent {
    uint32_t width, height;
} BandExtent;
extern BandExtent band_saved_frame_extent(BandSurface display, u32 destination_base,
                                          u32 destination_pitch, u32 tile_bytes,
                                          u32 columns, u32 rows);
_Static_assert(sizeof(BandSurface) == 24 && sizeof(BandView) == 12 && sizeof(BandExtent) == 8,
               "Blit ABI mismatch");
_Static_assert(MAX_SURFACES <= 64, "Review the Rust surface limit for this SDK");
extern BandView band_select_view(const BandSurface *surfaces, uint32_t count,
                                 uint32_t address, uint32_t pitch, uint32_t width,
                                 uint32_t height, uint32_t source);

static int band_blit_view(uint32_t location, uint32_t address, uint32_t pitch,
                          uint32_t width, uint32_t height, enum BlitSide side,
                          uint32_t *x, uint32_t *y) {
    BandSurface surfaces[MAX_SURFACES] = {0};
    for (uint32_t i = 0; i < g.n_surfaces; ++i) {
        const surface_t *s = &g.surfaces[i];
        if (s->tex && s->location == location && ld_surface_texel_bytes(s->fmt) == 4)
            surfaces[i] = (BandSurface){s->last_write_serial, s->offset, s->pitch, s->w, s->h};
    }
    const BandView view = band_select_view(surfaces, g.n_surfaces, address, pitch,
                                           width, height, side == src_view);
    if (view.slot < 0 || (u32)view.slot >= g.n_surfaces) return -1;
    g.color_used[view.slot] = g_ld_frames;
    *x = view.x;
    *y = view.y;
    return view.slot;
}

static u32 band_color_tile_bytes(u32 base, u32 pitch) {
    for (u8 index = 0; index < CELL_GCM_MAX_TILE_COUNT; ++index) {
        const CellGcmTileInfo *tile = cellGcmGetTileInfo(index);
        if (tile && tile->bound && !(tile->tile & 1u) && tile->format == 7 &&
            tile->offset == base && tile->pitch == pitch)
            return tile->size;
    }
    return 0;
}

// Only allocate a frame view at the start of a display save. Subsequent
// rectangles resolve through the same pitch-aware lookup as any other copy.
static u32 band_allocate_copy_target(int source, u32 address, u32 location, u32 destination,
                                     u32 pitch, u32 width, u32 height) {
    const surface_t *src = &g.surfaces[source];
    if (!location && !src->location && address == src->offset) {
        for (u32 i = 0; i < 8; ++i) {
            const display_buffer_t *display = &g.display_buffers[i];
            if (!display->valid || display->location != src->location ||
                display->offset != address || display->pitch != src->pitch ||
                display->width != src->w || display->height != src->h)
                continue;
            const u32 bytes = band_color_tile_bytes(address, src->pitch);
            if (!bytes || bytes != band_color_tile_bytes(destination, pitch)) break;
            const BandSurface frame = {src->last_write_serial, address, src->pitch, src->w, src->h};
            const BandExtent extent = band_saved_frame_extent(frame, destination, pitch, bytes, width, height);
            if (!extent.width) break;
            const u32 slot = surface_get(location, destination, extent.width, extent.height, src->fmt);
            if (slot != LD_INVALID_SURFACE) g.surfaces[slot].pitch = pitch;
            return slot;
        }
    }
    return surface_get(location, destination, pitch / 4u, height, src->fmt);
}
