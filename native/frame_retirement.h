#pragma once
// The list can be reset after submission. Its allocator and every referenced
// upload range must stay live until the queue reaches the retirement fence.
extern _Bool band_overlap_present(void);
static void band_wait_for_submission(ld_flush_reason reason, u64 v);
static void band_retire_commands(ld_flush_reason reason, u64 v);

static int band_has_frame_capacity(void) {
    // Keep headroom for a busy stage and bound command allocator growth.
    // Each ring still enforces its own exact size check before every write.
    return g.retained_frames < 7 && g.vb_used < VERT_BUFFER_SIZE / 2 &&
        g.ib_used < INDEX_BUFFER_SIZE / 2 && g.cb_used < CB_RING_BYTES / 2 &&
        g.ps_cb_used < PS_CB_RING_BYTES / 2 && g.srv_ring_used < SRV_RING_TABLES / 2 &&
        g.smp_ring_used < SMP_RING_TABLES / 2 && g.upload_used < UPLOAD_SIZE / 4 &&
        g.n_retired_textures < MAX_RETIRED_TEXTURES / 2;
}

static int band_can_append(ld_flush_reason reason) {
    if (reason != LD_FLUSH_PRESENT || FAILED(g.scene_present_result) ||
        g_ld_debug_layer_enabled || g.sample_pending || !band_overlap_present()) return 0;
#if defined(YZ_PERF_PROFILE)
    // Compare nearby draws in symmetric blocks to reduce bias from camera changes.
    static int compare = -1;
    if (compare < 0) compare = getenv("BAND_COMPARE_PRESENT") != NULL;
    if (compare) {
        const unsigned block = (g_ld_frames / 16u) % 4u;
        const int overlap = block == 1 || block == 2;
        if (!(g_ld_frames % 16u))
            fprintf(stderr, "[frame-mode] first=%u overlap=%d\n", g_ld_frames + 1, overlap);
        if (!overlap) return 0;
    }
#endif
    return band_has_frame_capacity();
}

static void band_finish_submission(ld_flush_reason reason, u64 fence) {
    const u64 completed = band_can_append(reason)
        ? g.fence->lpVtbl->GetCompletedValue(g.fence) : fence;
    if (completed >= fence) {
        band_retire_commands(reason, fence);
        if (!g.ready) return;
        g.pending_present = 0;
        g.retained_frames = 0;
        return;
    }

    // Limit the CPU lead to one queued frame. The latest submission can run
    // while the CPU records the next list into unused allocator space.
    if (completed < g.pending_present) {
        band_wait_for_submission(reason, g.pending_present);
        if (!g.ready) return;
    }

    const HRESULT result = g.list->lpVtbl->Reset(g.list, g.alloc, NULL);
    if (FAILED(result)) {
        fprintf(stderr, "[d3d-fail] Cannot continue recording hr=0x%08lX\n", (unsigned long)result);
        ld_dump_dred("Reset", result);
        g.ready = 0;
        return;
    }
    g.bound_scene_pipeline = NULL;
    g.draws_since_flush = 0;
    g.pending_present = fence;
    ++g.retained_frames;
#if defined(YZ_PERF_PROFILE)
    if (++g.deferred_present_count % 240 == 0)
        fprintf(stderr, "[frame-fence] deferred=%u\n", g.deferred_present_count);
#endif
}
