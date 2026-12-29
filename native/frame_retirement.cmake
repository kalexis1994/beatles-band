# Share the SDK's device-loss checks, event wait and resource retirement
# between full flushes and the periodic recycling of transient GPU storage.
band_replace_live_site("frame retirement state" "    HRESULT scene_present_result;" [=[
    HRESULT scene_present_result;
    u64 pending_present;
    u32 retained_frames, deferred_present_count;]=])

set(wait_start "    const u64 completed = g.fence->lpVtbl->GetCompletedValue(g.fence);")
set(wait_end "    g.draws_since_flush = 0;")
string(FIND "${live_code}" "${wait_start}" wait_offset)
string(FIND "${live_code}" "${wait_end}" reset_offset)
if(wait_offset LESS 0 OR reset_offset LESS_EQUAL wait_offset)
    message(FATAL_ERROR "Review the SDK command retirement boundary")
endif()
string(LENGTH "${wait_end}" reset_length)
math(EXPR wait_length "${reset_offset} - ${wait_offset} + ${reset_length}")
string(SUBSTRING "${live_code}" ${wait_offset} ${wait_length} retirement)
# Waiting for the previous presentation must not recycle the allocator or
# release any texture referenced by the submission that just reached the queue.
string(FIND "${retirement}" "    ld_drain_info_queue(\"flush\");" recycle_start)
if(recycle_start LESS 1)
    message(FATAL_ERROR "Review the SDK fence and resource lifetime boundary")
endif()
string(SUBSTRING "${retirement}" 0 ${recycle_start} wait_body)
string(SUBSTRING "${retirement}" ${recycle_start} -1 recycle_body)
band_replace_live_site("queue retirement" "${retirement}" "    band_finish_submission(reason, v);")
set(flush_signature "static void ld_flush(ld_flush_reason reason)\n{")
band_replace_live_site("shared command retirement" "${flush_signature}"
    "#include \"${CMAKE_CURRENT_LIST_DIR}/frame_retirement.h\"
static void band_wait_for_submission(ld_flush_reason reason, u64 v)
{
${wait_body}}

static void band_retire_commands(ld_flush_reason reason, u64 v)
{
    band_wait_for_submission(reason, v);
    if (!g.ready) return;
${recycle_body}
}

${flush_signature}")
band_replace_live_site("command allocator reuse" [=[
    g.alloc->lpVtbl->Reset(g.alloc);
    g.bound_scene_pipeline = NULL;
    g.list->lpVtbl->Reset(g.list, g.alloc, NULL);]=] [=[
    g.bound_scene_pipeline = NULL;
    HRESULT reset_hr = g.alloc->lpVtbl->Reset(g.alloc);
    if (SUCCEEDED(reset_hr)) reset_hr = g.list->lpVtbl->Reset(g.list, g.alloc, NULL);
    if (FAILED(reset_hr)) {
        fprintf(stderr, "[d3d-fail] Command reset hr=0x%08lX\n", (unsigned long)reset_hr);
        ld_dump_dred("Reset", reset_hr);
        g.ready = 0;
        return;
    }]=])

# All cursor resets inside a frame already follow a blocking SDK flush.
# Keep the tail of every ring across presentations that only reset the list.
band_replace_live_site("preserve in-flight upload ranges" [=[
    g.vb_used = 0; g.ib_used = 0; g.cb_used = 0; g.ps_cb_used = 0;
    g.srv_ring_used = 0; g.smp_ring_used = 0;]=] [=[
    if (!g.pending_present) {
        band_retire_vertices();
        g.ib_used = 0; g.cb_used = 0; g.ps_cb_used = 0;
        g.srv_ring_used = 0; g.smp_ring_used = 0;
    }]=])
band_replace_live_site("song stream retirement"
    "    if (g.ready) band_prepare_song_frame(g.pipeline_cache, g.texture_cache);"
    "    if (g.ready && !g.pending_present) band_prepare_song_frame(g.pipeline_cache, g.texture_cache);")

# Movie upload writes at offset zero. Other textures append until a full chain needs a rewind.
band_replace_live_site("movie upload fence" "    if (!g.ready || !rgba) {" [=[
    if (g.ready && g.pending_present) ld_flush(LD_FLUSH_MOVIE);
    if (!g.ready || !rgba) {]=])
band_replace_live_site("2D texture staging" [=[
static ID3D12Resource* create_texture_mipped(DXGI_FORMAT fmt, const tex_level_t* lv, u32 n)
{
    if (n == 0) return NULL;]=] [=[
static ID3D12Resource* create_texture_mipped(DXGI_FORMAT fmt, const tex_level_t* lv, u32 n)
{
    if (!band_reserve_texture_upload(lv, n, 1)) return NULL;]=])
band_replace_live_site("cube texture staging" [=[
    DXGI_FORMAT fmt, const tex_level_t* lv, u32 n_mips)
{
    if (!n_mips) return NULL;]=] [=[
    DXGI_FORMAT fmt, const tex_level_t* lv, u32 n_mips)
{
    if (!band_reserve_texture_upload(lv, n_mips, 6)) return NULL;]=])
