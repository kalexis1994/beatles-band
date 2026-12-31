#pragma once
// Included beside the SDK's draw context. Reuse SDK-owned capacity only.
// The SDK handles growth, disjoint ranges, mixed sources and restart cuts.
extern u32 band_prepare_indices(const u8 *source, u32 count, u32 base, u32 restart,
                                rsx_vertex_ref *vertices, u32 *indices, rsx_vertex_ref bounds[2]);

typedef const u8 *(*BandIndexReader)(u32 location, u32 offset, u32 bytes);

static int band_read_index_stream(BandIndexReader read_bytes, const rsx_dsp_index_array *array,
                                  u32 base, u32 restart, rsx_vertex_ref bounds[2]) {
    if (array->is_u32 || dc.n_arr || dc.n_refs || !dc.n_idx || dc.n_cuts)
        return 0;
    const u32 first = dc.idx[0].first;
    u64 count = 0;
    for (u32 i = 0; i < dc.n_idx; ++i) {
        if (dc.idx[i].first != first + count) return 0;
        count += dc.idx[i].count;
    }
    const u64 offset = array->offset + 2ull * first;
    if (count < 96 || count > 65536 || count > dc.cap_refs || count > dc.ref_remap.occurrence_capacity ||
        offset + 2 * count > 0x100000000ull)
        return 0;

    const u8 *source = read_bytes(array->location, (u32)offset, (u32)(2 * count));
    const u32 unique = band_prepare_indices(source, (u32)count, base, restart, dc.refs,
                                            dc.ref_remap.occurrence_to_unique, bounds);
    if (!unique) return 0;
    dc.n_source_refs = (u32)count;
    dc.n_refs = unique;
    dc.refs_remapped = unique < count;
    return 1;
}

// A modulo/divisor can change both extrema. Let the SDK walk the original
// references unless every active attribute uses ordinary vertex addressing.
#include "rsx_vertex_formats.h"
static int band_plain_fetch(const rsx_vertex_fetch_plan *plan) {
    for (u32 slot = 0; slot < plan->layout.count; ++slot) {
        const u32 attr = plan->layout.attrs[slot];
        if (!rsx_vertex_freq_plain(plan->attr[attr].desc.frequency,
                                   (plan->divider_mask >> attr) & 1u)) return 0;
    }
    return 1;
}
