#pragma once

// State belongs to the active command list. Every scene re-entry after
// a reset or an auxiliary pass invalidates both flags in draw_batch.h.
static void band_bind_scene_raster(const D3D12_VIEWPORT *viewport, const D3D12_RECT *scissor,
                                   u32 stencil, D3D12_GPU_DESCRIPTOR_HANDLE sampler) {
    if (!g.scene_raster_bound || g.scene_sampler_table != sampler.ptr) {
        g.list->lpVtbl->SetGraphicsRootDescriptorTable(g.list, 2, sampler);
        g.scene_sampler_table = sampler.ptr;
    }
    if (!g.scene_raster_bound || memcmp(viewport, &g.scene_viewport, sizeof(*viewport))) {
        g.list->lpVtbl->RSSetViewports(g.list, 1, viewport);
        g.scene_viewport = *viewport;
    }
    if (!g.scene_raster_bound || memcmp(scissor, &g.scene_scissor, sizeof(*scissor))) {
        g.list->lpVtbl->RSSetScissorRects(g.list, 1, scissor);
        g.scene_scissor = *scissor;
    }
    if (!g.scene_raster_bound || g.scene_stencil != stencil) {
        g.list->lpVtbl->OMSetStencilRef(g.list, stencil);
        g.scene_stencil = stencil;
    }
    g.scene_raster_bound = 1;
}

static void band_draw_indexed(u32 count) {
    if (!g.scene_index_bound) {
        const D3D12_INDEX_BUFFER_VIEW view = {
            g.ib->lpVtbl->GetGPUVirtualAddress(g.ib), INDEX_BUFFER_SIZE, DXGI_FORMAT_R32_UINT
        };
        g.list->lpVtbl->IASetIndexBuffer(g.list, &view);
        g.scene_index_bound = 1;
    }
    g.list->lpVtbl->DrawIndexedInstanced(g.list, count, 1, g.ib_used / sizeof(u32), 0, 0);
}
