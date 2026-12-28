#pragma once
// Exercise the actual provider on the renderer's queue before a song starts.
// These inputs have no guest addresses and never enter the texture cache.
static int band_create_warm_inputs(ID3D12Resource **inputs, ID3D12DescriptorHeap **views) {
    D3D12_DESCRIPTOR_HEAP_DESC descriptors = {0};
    descriptors.Type = D3D12_DESCRIPTOR_HEAP_TYPE_RTV;
    descriptors.NumDescriptors = 3;
    if (FAILED(g.dev->lpVtbl->CreateDescriptorHeap(g.dev, &descriptors,
        &IID_ID3D12DescriptorHeap, (void**)views))) return 0;
    return band_create_inputs(inputs, g.scene_width, g.scene_height, D3D12_RESOURCE_STATE_RENDER_TARGET);
}

static void band_warm_reconstruction(void) {
    if (!g.provider || !g.ready) return;
#if defined(YZ_PERF_PROFILE)
    if (getenv("BAND_SKIP_TEMPORAL_WARMUP")) return;
#endif
    LARGE_INTEGER start, end, frequency;
    QueryPerformanceFrequency(&frequency);
    QueryPerformanceCounter(&start);
    ID3D12Resource *resources[4] = {NULL, NULL, NULL, g.reconstructed};
    ID3D12DescriptorHeap *views = NULL;
    if (!band_create_warm_inputs(resources, &views)) {
        fprintf(stderr, "[motion] Warmup allocation failed, deferring to gameplay\n");
        band_release_inputs(resources);
        if (views) views->lpVtbl->Release(views);
        return;
    }
    D3D12_CPU_DESCRIPTOR_HANDLE rtv;
    views->lpVtbl->GetCPUDescriptorHandleForHeapStart(views, &rtv);
    const UINT step = g.dev->lpVtbl->GetDescriptorHandleIncrementSize(g.dev, D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
    const float clear[3][4] = {{0.18f, 0.18f, 0.18f, 1.f}, {1.f}, {0.f}};
    D3D12_RESOURCE_BARRIER barriers[4] = {0};
    for (unsigned i = 0; i < 4; ++i) {
        if (i < 3) {
            g.dev->lpVtbl->CreateRenderTargetView(g.dev, resources[i], NULL, rtv);
            g.list->lpVtbl->ClearRenderTargetView(g.list, rtv, clear[i], 0, NULL);
            rtv.ptr += step;
        }
        D3D12_RESOURCE_TRANSITION_BARRIER *transition = &barriers[i].Transition;
        transition->pResource = resources[i];
        transition->Subresource = D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
        transition->StateBefore = i < 3 ? D3D12_RESOURCE_STATE_RENDER_TARGET : D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
        transition->StateAfter = i < 3 ? D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE : D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
    }
    g.list->lpVtbl->ResourceBarrier(g.list, 4, barriers);
    const float jitter[2] = {0};
    const int ok = band_dispatch_reconstruction(g.reconstruction, g.provider, g.list,
        resources, jitter, 16.667f, 1);
    barriers[3].Transition.StateBefore = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
    barriers[3].Transition.StateAfter = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
    g.list->lpVtbl->ResourceBarrier(g.list, 1, barriers + 3);
    // RTV handles are consumed during recording. Transfer the textures to
    // the fence owner before submission, including on device loss.
    views->lpVtbl->Release(views);
    for (unsigned i = 0; i < 3; ++i) retire_texture(resources[i]);
    // The first real frame still resets history because motion_frames is zero.
    ld_flush(LD_FLUSH_PRELOAD);
    if (!g.ready) return;
    QueryPerformanceCounter(&end);
    fprintf(stderr, "[motion] warmup provider=%u raster=%ux%u success=%d elapsed_ms=%.2f\n",
        g.provider, g.scene_width, g.scene_height, ok,
        1000.0 * (end.QuadPart - start.QuadPart) / frequency.QuadPart);
}
