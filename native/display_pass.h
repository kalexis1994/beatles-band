#pragma once
// Both presentation paths write RGBA8, ending in PRESENT (COMMON). Keep
// the original direct copy for SDR when the output matches the source.
static ID3D12Resource *band_output_target(u32 index) {
    return g.output_hdr || g.canvas_width != g.width || g.output_width != g.width || g.output_height != g.height
        ? g.output_source : g.backbuf[index];
}

static void band_draw_output(u32 index, u32 slot) {
    D3D12_RESOURCE_BARRIER barriers[3] = {0};
    const int lighting = g.stage_lighting && slot < MAX_SURFACES && g.light_valid[slot];
    const u32 count = lighting ? 3 : 2;
    if (lighting) {
        barriers[2].Transition.pResource = g.light[slot];
        barriers[2].Transition.StateBefore = D3D12_RESOURCE_STATE_RENDER_TARGET;
        barriers[2].Transition.StateAfter = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
    }
    barriers[0].Transition.pResource = g.output_source;
    barriers[0].Transition.StateAfter = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
    barriers[1].Transition.pResource = g.backbuf[index];
    barriers[1].Transition.StateAfter = D3D12_RESOURCE_STATE_RENDER_TARGET;
    g.list->lpVtbl->ResourceBarrier(g.list, count, barriers);

    const D3D12_CPU_DESCRIPTOR_HANDLE rtv = rtv_handle(index);
    D3D12_GPU_DESCRIPTOR_HANDLE image;
    g.output_heap->lpVtbl->GetGPUDescriptorHandleForHeapStart(g.output_heap, &image);
    if (lighting) image.ptr += (u64)(slot + 1) * 2 * g.srv_step;
    // Movie uploads occupy only the logical frame in the presentation texture.
    const int movie = slot == LD_INVALID_SURFACE;
    const float rect[] = {0, 0, movie ? (float)g.width / g.canvas_width : 1.f,
                          movie ? (float)g.height / g.canvas_height : 1.f, g.output_headroom};
    const D3D12_VIEWPORT viewport = {0, 0, (float)g.output_width, (float)g.output_height, 0, 1};
    const D3D12_RECT bounds = {0, 0, (LONG)g.output_width, (LONG)g.output_height};
    g.bound_scene_pipeline = NULL;
    g.list->lpVtbl->OMSetRenderTargets(g.list, 1, &rtv, FALSE, NULL);
    g.list->lpVtbl->SetDescriptorHeaps(g.list, 1, &g.output_heap);
    g.list->lpVtbl->SetPipelineState(g.list, band_scaled_pipeline(band_output_format(g.output_hdr), g.output_hdr));
    g.list->lpVtbl->SetGraphicsRootSignature(g.list, g_sblit_rs);
    g.list->lpVtbl->SetGraphicsRoot32BitConstants(g.list, 0, 5, rect, 0);
    g.list->lpVtbl->SetGraphicsRootDescriptorTable(g.list, 1, image);
    g.list->lpVtbl->RSSetViewports(g.list, 1, &viewport);
    g.list->lpVtbl->RSSetScissorRects(g.list, 1, &bounds);
    g.list->lpVtbl->IASetPrimitiveTopology(g.list, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    g.list->lpVtbl->DrawInstanced(g.list, 3, 1, 0, 0);

    for (u32 i = 0; i < count; ++i) {
        D3D12_RESOURCE_TRANSITION_BARRIER *transition = &barriers[i].Transition;
        const D3D12_RESOURCE_STATES previous = transition->StateBefore;
        transition->StateBefore = transition->StateAfter;
        transition->StateAfter = previous;
    }
    g.list->lpVtbl->ResourceBarrier(g.list, count, barriers);
}
