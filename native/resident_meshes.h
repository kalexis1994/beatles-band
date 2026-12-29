#pragma once

// Only called after a blocking flush. Keep cursors monotonic even if a draw
// fails a later pipeline or texture check and never reaches DrawIndexed.
static void band_rewind_vertices(void) {
    band_rewind_meshes(g.resident_meshes);
    g.vb_used = 0;
    g.resident_bytes = 0;
}

// Retired transient draws are reusable immediately. Keep the opposite end
// intact while there is room for another busy frame.
static void band_retire_vertices(void) {
    g.vb_used = 0;
    if (g.resident_bytes >= VERT_BUFFER_SIZE / 2) band_rewind_vertices();
}

static int band_use_resident_meshes(void) {
    if (!g.resident_meshes) return 0;
#if defined(YZ_PERF_PROFILE)
    static int compare = -1;
    if (compare < 0) compare = getenv("BAND_COMPARE_GEOMETRY") != NULL;
    if (compare) {
        static u32 previous = UINT32_MAX;
        const u32 block = (g_ld_frames / 16u) % 4u;
        const int reuse = block == 1 || block == 2;
        if (previous != g_ld_frames && !(g_ld_frames % 16u))
            fprintf(stderr, "[mesh-mode] first=%u reuse=%d\n", g_ld_frames + 1, reuse);
        previous = g_ld_frames;
        return reuse;
    }
#endif
    return 1;
}

static bool band_fetch_mesh(void) {
    const rsx_vertex_fetch_plan *plan = &dc.fetch_plan;
    const rsx_vertex_fetch_attr *position = &plan->attr[0];
    if (!band_use_resident_meshes() || !dc.refs_remapped || dc.n_refs < 96 ||
        dc.n_refs > 65536 || position->stable_last - position->stable_first >= 2u * dc.n_refs)
        return band_fetch_interleaved(plan, dc.refs, dc.n_refs, dc.compact_verts, NULL, NULL);

    if (g.resident_bytes > VERT_BUFFER_SIZE || g.vb_used > VERT_BUFFER_SIZE - g.resident_bytes)
        return false;
    const u32 boundary = VERT_BUFFER_SIZE - g.resident_bytes;
    BandVertexRange range = {0, boundary, boundary - g.vb_used};
    if (!band_fetch_interleaved(plan, dc.refs, dc.n_refs, dc.compact_verts, g.resident_meshes, &range))
        return false;
    const u64 end = (u64)range.offset + range.bytes;
    const int fresh = range.offset < boundary;
    if (range.bytes != (u64)dc.n_refs * plan->layout.stride || range.offset < g.vb_used ||
        end > VERT_BUFFER_SIZE || (fresh && end != boundary)) {
        band_rewind_meshes(g.resident_meshes);
        return false;
    }
    if (fresh) {
        memcpy(g.vb_mapped + range.offset, dc.compact_verts, range.bytes);
        g.resident_bytes += range.bytes;
#if defined(YZ_PERF_PROFILE)
        g_ld_profile.total.vertex_upload_bytes += range.bytes;
#endif
    }
    dc.resident = range;
    return true;
}
