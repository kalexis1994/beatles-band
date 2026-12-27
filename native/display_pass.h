#pragma once
// Both presentation paths write RGBA8, ending in PRESENT (COMMON). Keep
// the original direct copy for SDR when the output matches the source.
static ID3D12Resource *band_output_target(u32 index) {
    return g.output_hdr || g.output_width != g.width || g.output_height != g.height
        ? g.output_source : g.backbuf[index];
}

static void band_draw_output(u32 index) {
    D3D12_RESOURCE_BARRIER barriers[2] = {0};
    barriers[0].Transition.pResource = g.output_source;
    barriers[0].Transition.StateAfter = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
    barriers[1].Transition.pResource = g.backbuf[index];
    barriers[1].Transition.StateAfter = D3D12_RESOURCE_STATE_RENDER_TARGET;
    g.list->lpVtbl->ResourceBarrier(g.list, 2, barriers);

    const D3D12_CPU_DESCRIPTOR_HANDLE rtv = rtv_handle(index);
    D3D12_GPU_DESCRIPTOR_HANDLE image;
    g.output_heap->lpVtbl->GetGPUDescriptorHandleForHeapStart(g.output_heap, &image);
    const float rect[] = {0, 0, 1, 1};
    const D3D12_VIEWPORT viewport = {0, 0, (float)g.output_width, (float)g.output_height, 0, 1};
    const D3D12_RECT bounds = {0, 0, (LONG)g.output_width, (LONG)g.output_height};
    g.bound_scene_pipeline = NULL;
    g.list->lpVtbl->OMSetRenderTargets(g.list, 1, &rtv, FALSE, NULL);
    g.list->lpVtbl->SetDescriptorHeaps(g.list, 1, &g.output_heap);
    g.list->lpVtbl->SetPipelineState(g.list, band_scaled_pipeline(band_output_format(g.output_hdr), g.output_hdr));
    g.list->lpVtbl->SetGraphicsRootSignature(g.list, g_sblit_rs);
    g.list->lpVtbl->SetGraphicsRoot32BitConstants(g.list, 0, 4, rect, 0);
    g.list->lpVtbl->SetGraphicsRootDescriptorTable(g.list, 1, image);
    g.list->lpVtbl->RSSetViewports(g.list, 1, &viewport);
    g.list->lpVtbl->RSSetScissorRects(g.list, 1, &bounds);
    g.list->lpVtbl->IASetPrimitiveTopology(g.list, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    g.list->lpVtbl->DrawInstanced(g.list, 3, 1, 0, 0);

    for (int i = 0; i < 2; ++i) {
        barriers[i].Transition.StateBefore = barriers[i].Transition.StateAfter;
        barriers[i].Transition.StateAfter = D3D12_RESOURCE_STATE_COMMON;
    }
    g.list->lpVtbl->ResourceBarrier(g.list, 2, barriers);
}
