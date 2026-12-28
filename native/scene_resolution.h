#pragma once
// Reduced profiles rasterize into the upper-left region of the physical
// canvas. Expose only those texels to consumers using normalized UVs.

static BandSceneViewport band_scene_viewport(void) {
    return (BandSceneViewport){g.scene_width, g.scene_height, g.canvas_width, g.canvas_height};
}

static void band_release_inputs(ID3D12Resource **planes) {
    for (int i = 0; i < 3; ++i) {
        if (planes[i]) planes[i]->lpVtbl->Release(planes[i]);
        planes[i] = NULL;
    }
}

// Both paths must present identical color, depth and velocity formats to the
// provider. Only the warmup textures need to accept render target clears.
static int band_create_inputs(ID3D12Resource **planes, u32 width, u32 height,
                              D3D12_RESOURCE_STATES initial_state) {
    const DXGI_FORMAT formats[] = {
        DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R16G16_FLOAT
    };
    D3D12_HEAP_PROPERTIES heap = {0};
    heap.Type = D3D12_HEAP_TYPE_DEFAULT;
    D3D12_RESOURCE_DESC desc = {0};
    desc.Dimension = D3D12_RESOURCE_DIMENSION_TEXTURE2D;
    desc.Width = width;
    desc.Height = height;
    desc.DepthOrArraySize = desc.MipLevels = desc.SampleDesc.Count = 1;
    if (initial_state == D3D12_RESOURCE_STATE_RENDER_TARGET)
        desc.Flags = D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
    for (int i = 0; i < 3; ++i) {
        desc.Format = formats[i];
        if (FAILED(g.dev->lpVtbl->CreateCommittedResource(g.dev, &heap, D3D12_HEAP_FLAG_NONE,
            &desc, initial_state, NULL,
            &IID_ID3D12Resource, (void**)&planes[i]))) return 0;
    }
    return 1;
}

static void band_copy_input(u32 plane, ID3D12Resource *source) {
    D3D12_TEXTURE_COPY_LOCATION locations[2] = {0};
    locations[0].pResource = source;
    locations[1].pResource = g.scene_inputs[plane];
    D3D12_RESOURCE_BARRIER barriers[2] = {0};
    for (int i = 0; i < 2; ++i) {
        D3D12_RESOURCE_TRANSITION_BARRIER *t = &barriers[i].Transition;
        t->pResource = locations[i].pResource;
        t->Subresource = D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
        t->StateBefore = !i && plane == 2 ? D3D12_RESOURCE_STATE_RENDER_TARGET
                                          : D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
        t->StateAfter = i ? D3D12_RESOURCE_STATE_COPY_DEST : D3D12_RESOURCE_STATE_COPY_SOURCE;
    }
    D3D12_BOX region = {0, 0, 0, g.scene_width, g.scene_height, 1};
    g.list->lpVtbl->ResourceBarrier(g.list, 2, barriers);
    g.list->lpVtbl->CopyTextureRegion(g.list, &locations[1], 0, 0, 0, &locations[0], &region);
    for (int i = 0; i < 2; ++i) {
        D3D12_RESOURCE_TRANSITION_BARRIER *t = &barriers[i].Transition;
        D3D12_RESOURCE_STATES before = t->StateBefore;
        t->StateBefore = t->StateAfter;
        t->StateAfter = before;
    }
    g.list->lpVtbl->ResourceBarrier(g.list, 2, barriers);
}

static void band_scene_raster(D3D12_VIEWPORT *viewport, D3D12_RECT *scissor, u32 color, u32 zslot) {
    // A later full-resolution draw can reuse these guest allocations. Stop
    // redirecting consumers once the original surface has been overwritten.
    if (!g.scaled_draw) {
        if (g.scene_slots[0] == SRV_SURFACE_BASE + color) g.scene_slots[0] = 0;
        if (zslot && g.scene_slots[1] == SRV_ZDEPTH_BASE + zslot - 1) g.scene_slots[1] = 0;
        return;
    }
    viewport->Width = (float)g.scene_width;
    viewport->Height = (float)g.scene_height;
    const BandSceneViewport logical = {g.scene_width, g.scene_height, g.width, g.height};
    band_scale_scissor(logical, scissor);
    g.scene_slots[0] = SRV_SURFACE_BASE + color;
    if (zslot) g.scene_slots[1] = SRV_ZDEPTH_BASE + zslot - 1;
    g.input_dirty[0] = g.input_dirty[1] = 1;
    ++g.scaled_draws;
}

// Called after the original surface barriers. Keep original slot identities
// until the focus pass has validated both the color and the depth owner.
static void band_resolve_inputs(u32 *slots) {
    for (u32 plane = 0; plane < 2; ++plane) {
        if (!g.input_dirty[plane] || !g.scene_slots[plane]) continue;
        for (u32 i = 0; i < SRV_TABLE_SIZE; ++i) {
            if (slots[i] != g.scene_slots[plane]) continue;
            ID3D12Resource *source = plane == 0
                ? g.surfaces[slots[i] - SRV_SURFACE_BASE].tex
                : g.zdepths[slots[i] - SRV_ZDEPTH_BASE].snapshot;
            if (source) {
                band_copy_input(plane, source);
                g.input_dirty[plane] = 0;
            }
            break;
        }
    }
}

static void band_bind_inputs(u32 *slots) {
    for (u32 plane = 0; plane < 2; ++plane) {
        if (g.input_dirty[plane] || !g.scene_slots[plane]) continue;
        for (u32 i = 0; i < SRV_TABLE_SIZE; ++i)
            if (slots[i] == g.scene_slots[plane]) slots[i] = SRV_CPU_HEAP_SLOTS + 1 + plane;
    }
}
