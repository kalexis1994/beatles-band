#pragma once
// Optional validation of the GPU product, sampled infrequently. Read the
// retired copy at the ordinary frame fence, never stall a draw for diagnostics.
static void band_copy_velocity_sample(void) {
    if (!g.motion_trace || (g.motion_frames % 120) != 15) return;
    const u32 pitch = (g.canvas_width * 4u + 255u) & ~255u;
    if (!g.velocity_sample) {
        D3D12_RESOURCE_DESC desc = {0};
        desc.Dimension = D3D12_RESOURCE_DIMENSION_BUFFER;
        desc.Width = (u64)pitch * g.canvas_height;
        desc.Height = desc.DepthOrArraySize = desc.MipLevels = desc.SampleDesc.Count = 1;
        desc.Layout = D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
        D3D12_HEAP_PROPERTIES heap = {0};
        heap.Type = D3D12_HEAP_TYPE_READBACK;
        if (FAILED(g.dev->lpVtbl->CreateCommittedResource(g.dev, &heap, D3D12_HEAP_FLAG_NONE, &desc,
                D3D12_RESOURCE_STATE_COPY_DEST, NULL, &IID_ID3D12Resource, (void**)&g.velocity_sample))) return;
    }
    D3D12_RESOURCE_BARRIER barrier = {0};
    barrier.Transition.pResource = g.velocity;
    barrier.Transition.StateBefore = D3D12_RESOURCE_STATE_RENDER_TARGET;
    barrier.Transition.StateAfter = D3D12_RESOURCE_STATE_COPY_SOURCE;
    g.list->lpVtbl->ResourceBarrier(g.list, 1, &barrier);
    D3D12_TEXTURE_COPY_LOCATION from = {0}, to = {0};
    from.pResource = g.velocity;
    to.pResource = g.velocity_sample;
    to.Type = D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;
    to.PlacedFootprint.Footprint = (D3D12_SUBRESOURCE_FOOTPRINT){
        DXGI_FORMAT_R16G16_FLOAT, g.canvas_width, g.canvas_height, 1, pitch
    };
    g.list->lpVtbl->CopyTextureRegion(g.list, &to, 0, 0, 0, &from, NULL);
    barrier.Transition.StateBefore = D3D12_RESOURCE_STATE_COPY_SOURCE;
    barrier.Transition.StateAfter = D3D12_RESOURCE_STATE_RENDER_TARGET;
    g.list->lpVtbl->ResourceBarrier(g.list, 1, &barrier);
    g.sample_pending = 1;
}

extern void band_report_motion(const void *, u32, u32, u32);
static void band_read_velocity_sample(void) {
    if (!g.sample_pending || !g.ready) return;
    g.sample_pending = 0;
    void *mapped = NULL;
    if (SUCCEEDED(g.velocity_sample->lpVtbl->Map(g.velocity_sample, 0, NULL, &mapped))) {
        band_report_motion(mapped, g.canvas_width, g.canvas_height, (g.canvas_width * 4u + 255u) & ~255u);
        const D3D12_RANGE empty = {0,0};
        g.velocity_sample->lpVtbl->Unmap(g.velocity_sample, 0, &empty);
    }
}
