#pragma once

extern u32 band_submit_draw_batch(u32 draws_since_flush);

// Rebind after resets and auxiliary passes. Each draw still selects its
// current shader resources, constants and render targets.
static void band_bind_scene_pipeline(ID3D12PipelineState *pipeline) {
    if (!g.bound_scene_pipeline) {
        g.scene_index_bound = 0;
        g.scene_raster_bound = 0;
        ID3D12DescriptorHeap *heaps[] = {g.srv_heap, g.smp_heap};
        g.list->lpVtbl->SetDescriptorHeaps(g.list, 2, heaps);
        g.list->lpVtbl->SetGraphicsRootSignature(g.list, g.rootsig_x);
        g.list->lpVtbl->IASetPrimitiveTopology(g.list, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    }
    if (g.bound_scene_pipeline != pipeline) {
        g.list->lpVtbl->SetPipelineState(g.list, pipeline);
        g.bound_scene_pipeline = pipeline;
    }
}

#include "scene_bindings.h"

// Reset only the recording interface. Resources, descriptors and upload
// cursors stay live until the ordered queue reaches the normal flush fence.
static void band_finish_draw(void) {
    if (!g.ready || g_ld_movie_mode || !band_submit_draw_batch(++g.draws_since_flush)) return;
    HRESULT result = g.list->lpVtbl->Close(g.list);
    if (SUCCEEDED(result)) {
        ID3D12CommandList *lists[] = {(ID3D12CommandList *)g.list};
        g.queue->lpVtbl->ExecuteCommandLists(g.queue, 1, lists);
        g.bound_scene_pipeline = NULL;
        result = g.list->lpVtbl->Reset(g.list, g.alloc, NULL);
    }
    if (FAILED(result)) {
        fprintf(stderr, "[d3d-fail] Cannot submit draw batch hr=0x%08lX\n", (unsigned long)result);
        ld_dump_dred("Draw batch", result);
        g.ready = 0;
    }
}
