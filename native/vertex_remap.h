#pragma once
#include <stddef.h>
#include <stdlib.h>
#include "rsx_vertex_compact.h"

_Static_assert(sizeof(rsx_vertex_ref) == 8 && offsetof(rsx_vertex_ref, vertex_id) == 0 &&
               offsetof(rsx_vertex_ref, base_index) == 4, "Vertex reference ABI mismatch");
extern u32 band_compact_vertices(rsx_vertex_ref *vertices, u32 count, u32 *indices, u32 capacity);

static int band_vertex_remap(rsx_vertex_remap *remap, rsx_vertex_ref *refs, u32 count, u32 *unique) {
    if (remap && refs && unique && count) {
        // Match the SDK allocator and lifetime. Reserve only the output map
        // before the first compact draw so growth doesn't build a hash table.
        if (count > remap->occurrence_capacity) {
            if ((size_t)count > SIZE_MAX / sizeof(u32)) return 0;
            u32 *map = realloc(remap->occurrence_to_unique, (size_t)count * sizeof *map);
            if (!map) return 0;
            remap->occurrence_to_unique = map;
            remap->occurrence_capacity = count;
        }
        const u32 used = band_compact_vertices(refs, count, remap->occurrence_to_unique,
                                               remap->occurrence_capacity);
        if (used) {
            *unique = used;
            return 1;
        }
    }
    return rsx_vertex_remap_build(remap, refs, count, unique);
}
