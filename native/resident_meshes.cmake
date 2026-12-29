# The live device owns both the mapped buffer and the lookup index. Draws
# can reference earlier ranges until a completed flush permits a rewind.
band_replace_live_site("mesh cache owner" "    void *vertex_compiler;"
    "    void *vertex_compiler;\n    void *resident_meshes;\n    u32 resident_bytes;")
band_replace_live_site("mesh cache init" "    g.vb->lpVtbl->Map(g.vb, 0, &rr, (void**)&g.vb_mapped);" [=[
    g.vb->lpVtbl->Map(g.vb, 0, &rr, (void**)&g.vb_mapped);
    if (g.vb_mapped && !getenv("BAND_STREAM_VERTICES") && !getenv("RSX_DRAW_CSV") &&
        !getenv("RSX_A010_GEOM") && !g_ld_debug_layer_enabled)
        g.resident_meshes = band_open_meshes();]=])
band_replace_live_site("mesh cache cleanup" "    band_close_vertex_compiler(g.vertex_compiler);" [=[
    band_close_meshes(g.resident_meshes);
    g.resident_meshes = NULL;
    band_close_vertex_compiler(g.vertex_compiler);]=])
band_replace_live_site("mesh range" "} draw_ctx;" "    BandVertexRange resident;\n} draw_ctx;")
band_replace_live_site("clear mesh range" "    dc.n_arr = dc.n_idx = dc.n_verts = dc.n_refs = 0;"
    "    dc.resident = (BandVertexRange){0};\n    dc.n_arr = dc.n_idx = dc.n_verts = dc.n_refs = 0;")
band_replace_live_site("resident upload" "static void fetch_batches_hoisted("
    "#include \"${CMAKE_CURRENT_LIST_DIR}/resident_meshes.h\"\nstatic void fetch_batches_hoisted(")
band_replace_live_site("movie vertex rewind" "static void ld_movie_reset_rings(void)\n{\n    g.vb_used = 0;"
    "static void ld_movie_reset_rings(void)\n{\n    band_rewind_vertices();")
band_replace_live_site("vertex ring recycle" [=[
        ld_flush(LD_FLUSH_VERTEX_RING);
        g.vb_used = 0;]=] [=[
        ld_flush(LD_FLUSH_VERTEX_RING);
        if (!g.ready) return;
        // An index-only overflow must preserve the current vertex range.
        if (!dc.resident.bytes) band_rewind_vertices();]=])
band_replace_live_site("transient upload limit"
    "    if ((u64)g.vb_used + draw_vb_bytes > vb_capacity ||"
    "    if ((u64)g.vb_used + g.resident_bytes + draw_vb_bytes > vb_capacity ||")
band_replace_live_site("vertex upload size" "    const u64 draw_vb_bytes = (u64)uploaded_vertices * vertex_stride;"
    "    const u64 draw_vb_bytes = dc.resident.bytes ? 0 : (u64)uploaded_vertices * vertex_stride;")
band_replace_live_site("vertex buffer range" [=[
    vbv.BufferLocation = g.vb->lpVtbl->GetGPUVirtualAddress(g.vb) + g.vb_used;
    vbv.StrideInBytes = vertex_stride;
    vbv.SizeInBytes = (u32)draw_vb_bytes;]=] [=[
    vbv.BufferLocation = g.vb->lpVtbl->GetGPUVirtualAddress(g.vb) +
        (dc.resident.bytes ? dc.resident.offset : g.vb_used);
    vbv.StrideInBytes = vertex_stride;
    vbv.SizeInBytes = dc.resident.bytes ? dc.resident.bytes : (u32)draw_vb_bytes;]=])
