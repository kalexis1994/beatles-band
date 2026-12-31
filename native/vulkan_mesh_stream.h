#pragma once
#include "mesh_stream.h"
#include "rsx_commands.h"

// The DMA selector is a boolean. The vertex resolver expects an RSX location.
static const u8 *band_vk_index_bytes(u32 selector, u32 offset, u32 bytes) {
    const u32 location = selector ? RSX_LOCATION_MAIN : RSX_LOCATION_LOCAL;
    return eng_fetch_ptr(NULL, location, offset, bytes);
}

static const u32 *band_vk_triangle_indices(u32 primitive, u32 count) {
    if (primitive != RSX_PRIMITIVE_TRIANGLES || !dc.refs_remapped || dc.n_cuts ||
        count > dc.n_source_refs || count > dc.ref_remap.occurrence_capacity)
        return NULL;
    return dc.ref_remap.occurrence_to_unique;
}
