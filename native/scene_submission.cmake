# Look up a live device slot only after the SDK forms the complete key.
# Keep the SDK lookup for cache-disabled runs and verify every index.
band_replace_live_site("live pipeline index" "    for (u32 i = 0; i < g.n_psos; i++) {" [=[
    if (g.pipeline_cache) {
        const u32 slot = band_live_pipeline_slot(g.pipeline_cache, key);
        if (slot < g.n_psos && g.psos[slot].key == key) {
#if defined(YZ_PERF_PROFILE)
            g_ld_profile.total.pso_probes++;
            g_ld_profile.total.pso_hits++;
#endif
            g.draw_flags = g.motion_flags[slot];
            return g.psos[slot].pso;
        }
    }
    for (u32 i = 0; i < g.n_psos; i++) {]=])
band_replace_live_site("index completed pipeline" "    g.n_psos++;" [=[
    g.n_psos++;
    if (g.pipeline_cache) band_index_live_pipeline(g.pipeline_cache, key, g.n_psos - 1);]=])

# A table always references a single source heap. Resolve its base once
# and still copy the current descriptors, including replaced textures.
foreach(heap IN ITEMS srv smp)
    string(TOUPPER "${heap}" table)
    band_replace_live_site("${heap} descriptor source"
        "    for (u32 i = 0; i < ${table}_TABLE_SIZE; i++)\n        src[i] = ${heap}_cpu(slots[i]);"
        "    const D3D12_CPU_DESCRIPTOR_HANDLE first = ${heap}_cpu(0);\n    for (u32 i = 0; i < ${table}_TABLE_SIZE; i++)\n        src[i].ptr = first.ptr + (size_t)slots[i] * g.${heap}_step;")
endforeach()

# The swap chain and the frame's completion signal use the same direct
# queue. Queue presentation before waiting for allocator reuse. Do not
# move retirement, ring resets, guest reference waits or movie presents.
band_replace_live_site("queued presentation result" "    u32 draws_since_flush;"
    "    u32 draws_since_flush;\n    HRESULT scene_present_result;")
band_replace_live_site("queue scene presentation"
    "    const u64 completed = g.fence->lpVtbl->GetCompletedValue(g.fence);" [=[
    if (reason == LD_FLUSH_PRESENT) {
#if defined(YZ_PERF_PROFILE)
        const LONGLONG present_begin = ld_profile_qpc();
#endif
        g.scene_present_result = g.swap->lpVtbl->Present(g.swap, g.output_sync, 0);
#if defined(YZ_PERF_PROFILE)
        band_present_ticks = ld_profile_qpc() - present_begin;
#endif
    }
    const u64 completed = g.fence->lpVtbl->GetCompletedValue(g.fence);]=])
band_replace_live_site("consume scene presentation" [=[
    ld_flush(LD_FLUSH_PRESENT);
    {
        const HRESULT present_hr = g.swap->lpVtbl->Present(g.swap, g.output_sync, 0);]=] [=[
    ld_flush(LD_FLUSH_PRESENT);
    if (g.ready) {
        const HRESULT present_hr = g.scene_present_result;]=])
