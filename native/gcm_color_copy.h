#pragma once
#include "color_copy.h"

// Only local color tiles are eligible. Main-memory stores can notify
// processors holding reservations and must always follow the SDK path.
static const CellGcmTileInfo *band_color_tile(u32 address, u32 pitch) {
    for (unsigned i = 0; i < CELL_GCM_MAX_TILE_COUNT; i++) {
        const CellGcmTileInfo *tile = &s_tiles[i];
        if (tile->bound && !(tile->tile & 1u) && tile->format == 7 &&
            tile->pitch == pitch && address >= tile->offset && address - tile->offset < tile->size)
            return tile;
    }
    return NULL;
}

static int band_copy_local_color(u32 src_pitch, u32 dst_pitch) {
    // NV3089 source copy, A8R8G8B8 into a linear NV3062 surface.
    // This title encodes each rectangle's origin in the two offsets.
    if (s_nv3089.src_dma != 0xFEED0000u || s_gcm2d.dst_dma != 0xFEED0000u ||
        s_nv3089.dst_surf != 0x313371c3u || s_nv309e.active ||
        s_nv3089.op != 3 || s_nv3089.fmt != 3 || s_gcm2d.color_fmt != 0xA ||
        s_nv3089.in_uv || s_nv3089.out_pt || s_nv3089.clip_pt ||
        src_pitch != dst_pitch || !rsx_draw_engine_enabled()) return 0;

    const CellGcmTileInfo *src = band_color_tile(s_nv3089.in_off, src_pitch);
    const CellGcmTileInfo *dst = band_color_tile(s_gcm2d.dst_offset, dst_pitch);
    if (!src || !dst || src->size != dst->size ||
        s_nv3089.in_off - src->offset != s_gcm2d.dst_offset - dst->offset) return 0;

    return band_engine_copy_color((BandColorCopy){
        src->offset, dst->offset, src->size, src_pitch, s_nv3089.in_off - src->offset,
        0, 0, s_nv3089.in_sz, s_nv3089.out_sz, s_nv3089.clip_sz, s_nv3089.ds_dx, s_nv3089.dt_dy
    });
}
