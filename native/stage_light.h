#pragma once
// Each live guest surface owns at most one high-precision light plane. Only
// registered display buffers and their frame saves need one. The guest's
// pitch, format, texture sampling and CPU readback stay unchanged.
#define BAND_LIGHT_FORMAT DXGI_FORMAT_R16G16B16A16_FLOAT
#define BAND_COLOR_AND_LIGHT 2u
extern _Bool band_lighting_outputs(char *shader, size_t capacity);
extern _Bool band_hdr_playing(_Bool previous);

// Stop using the companion for the rest of this session if a required
// export or allocation fails. Never feed an unrelated guest output to HDR.
static void band_disable_stage_light(const char *reason) {
    g.lighting_failed = 1;
    g.stage_lighting = 0;
    fprintf(stderr, "[display] %s. Keeping reference-white output.\n", reason);
}

static int band_stage_target(const rsx_dsp_surface *pass) {
    if (!g.stage_lighting || pass->color_format != 8 || pass->color_target != 1) return 0;
    for (u32 i = 0; i < 8; ++i) {
        const display_buffer_t *display = &g.display_buffers[i];
        if (display->valid && display->location == pass->color_location[0] &&
            display->offset == pass->color_offset[0] && display->pitch == pass->color_pitch[0] &&
            display->width == pass->clip_w && display->height == pass->clip_h)
            return 1;
    }
    return 0;
}

static D3D12_CPU_DESCRIPTOR_HANDLE band_light_rtv(u32 slot) {
    return rtv_handle(LD_SWAP_BUFFERS + MAX_SURFACES + slot);
}

static void band_clear_light(u32 slot) {
    if (g.light[slot] && g.light_valid[slot]) {
        const float zero[4] = {0};
        g.list->lpVtbl->ClearRenderTargetView(g.list, band_light_rtv(slot), zero, 0, NULL);
    }
}

static int band_begin_light(u32 slot) {
    if (g.light_valid[slot]) return 1;
    if (!g.light[slot]) {
        D3D12_HEAP_PROPERTIES props = {0};
        props.Type = D3D12_HEAP_TYPE_DEFAULT;
        D3D12_RESOURCE_DESC desc = {0};
        desc.Dimension = D3D12_RESOURCE_DIMENSION_TEXTURE2D;
        const BandCanvas extent = band_canvas_extent(g.surfaces[slot].w, g.surfaces[slot].h);
        desc.Width = extent.width;
        desc.Height = extent.height;
        desc.DepthOrArraySize = desc.MipLevels = desc.SampleDesc.Count = 1;
        desc.Format = BAND_LIGHT_FORMAT;
        desc.Flags = D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
        D3D12_CLEAR_VALUE clear = {0};
        clear.Format = desc.Format;
        if (FAILED(g.dev->lpVtbl->CreateCommittedResource(g.dev, &props, D3D12_HEAP_FLAG_NONE,
                &desc, D3D12_RESOURCE_STATE_RENDER_TARGET, &clear, &IID_ID3D12Resource,
                (void**)&g.light[slot]))) {
            band_disable_stage_light("Cannot allocate stage light");
            return 0;
        }
        g.dev->lpVtbl->CreateRenderTargetView(g.dev, g.light[slot], NULL, band_light_rtv(slot));
        D3D12_CPU_DESCRIPTOR_HANDLE table;
        g.output_heap->lpVtbl->GetCPUDescriptorHandleForHeapStart(g.output_heap, &table);
        table.ptr += (size_t)(slot + 1) * 2 * g.srv_step;
        g.dev->lpVtbl->CreateShaderResourceView(g.dev, g.output_source, NULL, table);
        table.ptr += g.srv_step;
        g.dev->lpVtbl->CreateShaderResourceView(g.dev, g.light[slot], NULL, table);
    }
    g.light_valid[slot] = 1;
    band_clear_light(slot);
    return 1;
}

// The game restores a saved scene in tiles before drawing the next HUD.
// Mirror the same rectangle and barriers, including partial edge tiles.
static void band_copy_light(u32 from, u32 to, u32 x, u32 y, const D3D12_BOX *box,
                            const D3D12_RESOURCE_BARRIER restore[2]) {
    if (!g.stage_lighting || (!g.light_valid[from] && !g.light_valid[to])) return;
    if (g.surfaces[to].w != g.width || g.surfaces[to].h != g.height) return;
    if (!g.light_valid[from]) {
        const float zero[4] = {0};
        const D3D12_RECT rect = {(LONG)x, (LONG)y, (LONG)(x + box->right - box->left),
                                 (LONG)(y + box->bottom - box->top)};
        g.list->lpVtbl->ClearRenderTargetView(g.list, band_light_rtv(to), zero, 1, &rect);
        return;
    }
    if (!band_begin_light(to)) return;
    D3D12_RESOURCE_BARRIER barriers[2] = {restore[0], restore[1]};
    barriers[0].Transition.pResource = g.light[from];
    barriers[1].Transition.pResource = g.light[to];
    D3D12_TEXTURE_COPY_LOCATION src = {0}, dst = {0};
    src.pResource = g.light[from];
    dst.pResource = g.light[to];
    for (int i = 0; i < 2; ++i) {
        barriers[i].Transition.StateAfter = barriers[i].Transition.StateBefore;
        barriers[i].Transition.StateBefore = D3D12_RESOURCE_STATE_RENDER_TARGET;
    }
    g.list->lpVtbl->ResourceBarrier(g.list, 2, barriers);
    g.list->lpVtbl->CopyTextureRegion(g.list, &dst, x, y, 0, &src, box);
    for (int i = 0; i < 2; ++i) {
        barriers[i].Transition.StateBefore = barriers[i].Transition.StateAfter;
        barriers[i].Transition.StateAfter = D3D12_RESOURCE_STATE_RENDER_TARGET;
    }
    g.list->lpVtbl->ResourceBarrier(g.list, 2, barriers);
}
