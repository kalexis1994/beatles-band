#pragma once

extern u32 band_submit_draw_batch(u32 draws_since_flush);

// Each draw rebinds its pipeline, descriptors and targets. Reset only the
// recording interface. The allocator, resources, descriptors and upload
// cursors stay live until the ordered queue reaches the normal flush fence.
static void band_finish_draw(void) {
    if (!g.ready || g_ld_movie_mode || !band_submit_draw_batch(++g.draws_since_flush)) return;
    HRESULT result = g.list->lpVtbl->Close(g.list);
    if (SUCCEEDED(result)) {
        ID3D12CommandList *lists[] = {(ID3D12CommandList *)g.list};
        g.queue->lpVtbl->ExecuteCommandLists(g.queue, 1, lists);
        result = g.list->lpVtbl->Reset(g.list, g.alloc, NULL);
    }
    if (FAILED(result)) {
        fprintf(stderr, "[d3d-fail] Cannot submit draw batch hr=0x%08lX\n", (unsigned long)result);
        ld_dump_dred("Draw batch", result);
        g.ready = 0;
    }
}
