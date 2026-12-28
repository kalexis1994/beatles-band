#pragma once
#include <stdbool.h>
#include "rsx_vertex_compact.h"

typedef struct BandVertexField {
    u32 offset, format, components;
} BandVertexField;

typedef struct BandVertexRange {
    u64 fingerprint;
    u32 offset, bytes;
} BandVertexRange;
_Static_assert(sizeof(BandVertexRange) == 16, "Review the vertex range ABI");

extern void *band_open_meshes(void);
extern void band_rewind_meshes(void *meshes);
extern void band_close_meshes(void *meshes);
extern bool band_unpack_vertices(const BandVertexField *fields, u32 mask, u32 first,
                                 const u8 *source, u32 records, const rsx_vertex_ref *refs,
                                 u32 count, u8 *output, void *meshes, BandVertexRange *range);

static bool band_fetch_interleaved(const rsx_vertex_fetch_plan *plan, const rsx_vertex_ref *refs,
                                   u32 count, u8 *output, void *meshes, BandVertexRange *range) {
    const rsx_vertex_fetch_attr *position = &plan->attr[0];
    if (count < 32 || !plan->guest_ptr || plan->inline_data || !position->stable_base ||
        position->stride != 36 || position->stable_last > 0xfffffu ||
        position->stable_last < position->stable_first ||
        plan->layout.stride != plan->layout.count * 16u)
        return false;

    BandVertexField fields[16] = {0};
    u32 seen = 0;
    for (u32 slot = 0; slot < plan->layout.count; ++slot) {
        const u32 index = plan->layout.attrs[slot];
        if (index >= 16 || (1u << index) <= seen) return false;
        seen |= 1u << index;
        const rsx_vertex_fetch_attr *a = &plan->attr[index];
        if (!a->stable_base || a->stride != position->stride || a->desc.frequency ||
            a->stable_first != position->stable_first || a->stable_last != position->stable_last ||
            a->desc.location != position->desc.location) return false;
        const uintptr_t offset = (uintptr_t)a->stable_base - (uintptr_t)position->stable_base;
        if (offset >= position->stride) return false;
        fields[index] = (BandVertexField){(u32)offset, a->desc.type, a->desc.size};
    }
    if (seen != plan->layout.mask) return false;

    // Individual attribute mappings do not guarantee the padding at the end
    // of the last record. Request the full span before lending it to Rust.
    const u32 records = position->stable_last - position->stable_first + 1;
    const u32 start = rsx_dsp_resolve_vertex_offset(plan->base_offset, position->desc.offset)
                    + position->stable_first * position->stride;
    const u8 *source = plan->guest_ptr(plan->guest_user, position->desc.location, start,
                                       records * position->stride);
    return source == position->stable_base &&
        band_unpack_vertices(fields, seen, position->stable_first, source, records, refs, count,
                             output, meshes, range);
}
