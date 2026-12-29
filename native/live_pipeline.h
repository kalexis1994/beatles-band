#pragma once

// Both builds use exactly the same inputs and output attachments. Temporary
// bytecode never enters a persistent cache or the shared driver library.
extern void *band_queue_live(void *, u32, const u32 *, u32, const u32 **, const u32 **);

static ID3DBlob *band_live_stage(const char *source, int vertex, void *compiler, int quick) {
    const u32 length = (u32)strlen(source);
    const u32 stage = vertex ? 'V' : 'P';
    const u64 hash = fnv1a(source, length, compiler ? 0x4458494c534d3630ull : 1469598103934665603ull);
    ID3DBlob *blob = shader_disk_cache_load(stage, source, length, hash);
    if (blob) return blob;
#if defined(YZ_PERF_PROFILE)
    const LONGLONG start = quick ? ld_profile_qpc() : 0;
#endif
    if (compiler) {
        blob = band_compile_stage(compiler, source, length, vertex);
    } else if (vertex) {
        if (FAILED(D3DCompile(source, length, "xvs", NULL, NULL, "main", "vs_5_0",
                              0, 0, &blob, NULL))) {
            if (blob) blob->lpVtbl->Release(blob);
            blob = NULL;
        }
    } else {
        blob = (ID3DBlob *)band_compile_pixel_locals(source, length, band_compile_pixel_source);
        if (!blob) blob = (ID3DBlob *)band_compile_pixel_source(source, length);
    }
#if defined(YZ_PERF_PROFILE)
    if (quick) {
        const u64 ticks = (u64)(ld_profile_qpc() - start);
        if (vertex) {
            ++g_ld_profile.total.vs_compile_calls;
            g_ld_profile.total.vs_compile_qpc += ticks;
        } else {
            ++g_ld_profile.total.ps_compile_calls;
            g_ld_profile.total.ps_compile_qpc += ticks;
        }
    }
#endif
    if (blob && !quick) shader_disk_cache_store(stage, source, length, hash, blob);
    return blob;
}

// The device, root signature and depth attachment are immutable until
// shutdown joins the worker. Only the render thread updates the profiler.
static void *band_live_build(const BandPipelineState *state, const char *vertex, const char *pixel,
                             _Bool quick) {
    render_state_t rs;
    memcpy(&rs, state->words, sizeof rs);
    if (rs.rt_count > 4 || state->attribute_mask > 0xffffu) return NULL;
    rsx_vertex_layout_plan layout;
    rsx_vertex_layout_plan_init(&layout, state->attribute_mask);
    void *compiler = quick ? g.vertex_compiler : NULL;
    if (quick && !compiler) return NULL;
    // The worker owns its DXC instance. Never change the shader model of
    // a cached vertex stage when specializing only the pixel shader.
    if (!quick && band_use_dxil(vertex, (u32)strlen(vertex))) {
        if (!g.worker_compiler) g.worker_compiler = band_open_vertex_compiler(g.dev);
        compiler = g.worker_compiler;
        if (!compiler) return NULL;
    }
    ID3DBlob *vs = band_live_stage(vertex, 1, compiler, quick);
    ID3DBlob *ps = vs ? band_live_stage(pixel, 0, compiler, quick) : NULL;

    ID3D12PipelineState *result = NULL;
    if (vs && ps) {
        D3D12_INPUT_ELEMENT_DESC elements[16];
        D3D12_GRAPHICS_PIPELINE_STATE_DESC descriptor =
            band_pipeline_descriptor(vs, ps, &rs, &layout, 1, elements);
#if defined(YZ_PERF_PROFILE)
        const LONGLONG start = quick ? ld_profile_qpc() : 0;
#endif
        HRESULT hr = g.dev->lpVtbl->CreateGraphicsPipelineState(g.dev, &descriptor,
            &IID_ID3D12PipelineState, (void **)&result);
        if (FAILED(hr)) result = NULL;
#if defined(YZ_PERF_PROFILE)
        if (quick) {
            ++g_ld_profile.total.create_pso_calls;
            g_ld_profile.total.create_pso_qpc += (u64)(ld_profile_qpc() - start);
        }
#endif
    }
    if (vs) vs->lpVtbl->Release(vs);
    if (ps) ps->lpVtbl->Release(ps);
    return result;
}

// Only called by the render thread after all outstanding submissions retire.
static void band_promote_pipeline(u32 slot, void *expected, void *optimized) {
    if (slot >= g.n_psos || g.psos[slot].pso != expected) return;
    ID3D12PipelineState *next = (ID3D12PipelineState *)optimized;
    next->lpVtbl->AddRef(next);
    g.psos[slot].pso->lpVtbl->Release(g.psos[slot].pso);
    g.psos[slot].pso = next;
    g.vertex_programs[slot] = NULL;
    g.pixel_programs[slot] = NULL;
}
