#pragma once
// DXGI adapter. Resize only between completed command lists. The guest
// surface and movie upload extents never follow the swap-chain extent.
typedef struct BandOutputRequest {
    u32 width, height, fullscreen, hdr, vsync, anisotropy;
    float scene_filters[3];
    u32 reconstruction, scaling_profile;
} BandOutputRequest;
_Static_assert(sizeof(BandOutputRequest) == 44, "Display request ABI mismatch");
extern BandOutputRequest band_startup_output(u32 hdr_available, u32 support);
extern BandOutputRequest band_display_request(void);
extern void band_display_result(u32 startup, u32 success, u32 hdr_available);
extern u32 band_hdr_monitor(IDXGISwapChain3 *swap, float *peak_nits);
extern float band_hdr_headroom(float peak_nits);

static void band_update_lighting(void) {
    g.stage_lighting = g.ready && g.output_hdr && !g.lighting_failed && band_hdr_playing(g.stage_lighting);
    if (!g.stage_lighting) memset(g.light_valid, 0, sizeof g.light_valid);
    band_finish_motion();
}
extern int band_size_window(HWND window, u32 width, u32 height, u32 fullscreen);

static void band_release_buffers(void) {
    for (u32 i = 0; i < LD_SWAP_BUFFERS; ++i) {
        if (g.backbuf[i]) g.backbuf[i]->lpVtbl->Release(g.backbuf[i]);
        g.backbuf[i] = NULL;
    }
}

static void band_close_output(void) {
    band_close_reconstruction(g.reconstruction);
    band_release_inputs(g.scene_inputs);
    band_drop_history(g.motion_history);
    if (g.velocity_sample) g.velocity_sample->lpVtbl->Release(g.velocity_sample);
    if (g.velocity) g.velocity->lpVtbl->Release(g.velocity);
    if (g.reconstructed) g.reconstructed->lpVtbl->Release(g.reconstructed);
    band_release_buffers();
    for (u32 i = 0; i < MAX_SURFACES; ++i) {
        if (g.light[i]) g.light[i]->lpVtbl->Release(g.light[i]);
        g.light[i] = NULL;
    }
    if (g.output_source) g.output_source->lpVtbl->Release(g.output_source);
    if (g.output_heap) g.output_heap->lpVtbl->Release(g.output_heap);
    if (g.output_hdr_pipeline) g.output_hdr_pipeline->lpVtbl->Release(g.output_hdr_pipeline);
    g.output_source = NULL;
    g.output_heap = NULL;
    g.output_hdr_pipeline = NULL;
}

static int band_open_output_source(void) {
    if (g.output_source) return 1;
    D3D12_DESCRIPTOR_HEAP_DESC heap = {0};
    heap.NumDescriptors = 2 * (1 + MAX_SURFACES);
    heap.Flags = D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
    if (FAILED(g.dev->lpVtbl->CreateDescriptorHeap(g.dev, &heap, &IID_ID3D12DescriptorHeap,
                                                   (void**)&g.output_heap))) return 0;
    D3D12_HEAP_PROPERTIES props = {0};
    props.Type = D3D12_HEAP_TYPE_DEFAULT;
    D3D12_RESOURCE_DESC desc = {0};
    desc.Dimension = D3D12_RESOURCE_DIMENSION_TEXTURE2D;
    desc.Width = g.canvas_width;
    desc.Height = g.canvas_height;
    desc.DepthOrArraySize = desc.MipLevels = desc.SampleDesc.Count = 1;
    desc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    if (FAILED(g.dev->lpVtbl->CreateCommittedResource(g.dev, &props, D3D12_HEAP_FLAG_NONE, &desc,
            D3D12_RESOURCE_STATE_COMMON, NULL, &IID_ID3D12Resource, (void**)&g.output_source))) {
        g.output_heap->lpVtbl->Release(g.output_heap);
        g.output_heap = NULL;
        return 0;
    }
    D3D12_CPU_DESCRIPTOR_HANDLE slot;
    g.output_heap->lpVtbl->GetCPUDescriptorHandleForHeapStart(g.output_heap, &slot);
    g.dev->lpVtbl->CreateShaderResourceView(g.dev, g.output_source, NULL, slot);
    slot.ptr += g.srv_step;
    D3D12_SHADER_RESOURCE_VIEW_DESC black = {0};
    black.Format = BAND_LIGHT_FORMAT;
    black.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE2D;
    black.Shader4ComponentMapping = D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
    black.Texture2D.MipLevels = 1;
    g.dev->lpVtbl->CreateShaderResourceView(g.dev, NULL, &black, slot);
    return 1;
}

static DXGI_FORMAT band_output_format(u32 hdr) {
    return hdr ? DXGI_FORMAT_R16G16B16A16_FLOAT : DXGI_FORMAT_R8G8B8A8_UNORM;
}

static int band_resize_output(u32 width, u32 height, u32 hdr) {
    band_release_buffers();
    HRESULT hr = g.swap->lpVtbl->ResizeBuffers(g.swap, LD_SWAP_BUFFERS, width, height,
                                               band_output_format(hdr), 0);
    if (FAILED(hr)) return 0;
    DXGI_COLOR_SPACE_TYPE space = hdr ? DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709
                                      : DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709;
    UINT support = 0;
    if (FAILED(g.swap->lpVtbl->CheckColorSpaceSupport(g.swap, space, &support)) ||
        !(support & DXGI_SWAP_CHAIN_COLOR_SPACE_SUPPORT_FLAG_PRESENT) ||
        FAILED(g.swap->lpVtbl->SetColorSpace1(g.swap, space))) return 0;
    for (u32 i = 0; i < LD_SWAP_BUFFERS; ++i) {
        if (FAILED(g.swap->lpVtbl->GetBuffer(g.swap, i, &IID_ID3D12Resource,
                                            (void**)&g.backbuf[i]))) return 0;
        g.dev->lpVtbl->CreateRenderTargetView(g.dev, g.backbuf[i], NULL, rtv_handle(i));
    }
    return 1;
}

#include "temporal_warmup.h"

typedef struct BandStartupOutput {
    BandOutputRequest request;
    u32 hdr_available;
    float peak_nits;
} BandStartupOutput;

// Resolve capabilities before building PSOs, but keep the loading screen on
// the initial swap chain until its last command list has completed.
static BandStartupOutput band_probe_output(void) {
    BandStartupOutput output = {0};
    output.hdr_available = band_hdr_monitor(g.swap, &output.peak_nits);
    g.motion_support = 0;
    g.reconstruction = band_open_reconstruction(g.dev, g.canvas_width, g.canvas_height, &g.motion_support);
    output.request = band_startup_output(output.hdr_available, g.motion_support);
    fprintf(stderr, "[pipelines] startup provider=%u hdr=%u\n",
            output.request.reconstruction, output.request.hdr);
    return output;
}

static void band_update_output(const BandStartupOutput *initial) {
    const u32 startup = initial != NULL;
    float peak_nits = initial ? initial->peak_nits : 0;
    u32 available = initial ? initial->hdr_available : 0;
    if (startup) {
        if (g.canvas_width != g.width && (!band_open_output_source() ||
            !band_scaled_pipeline(band_output_format(0), 0))) {
            fprintf(stderr, "[display] Cannot allocate the requested canvas presentation pass\n");
            g.ready = 0;
            return;
        }
    }
    BandOutputRequest next = initial ? initial->request : band_display_request();
    if (!next.width) return;
    // A settings request can arrive between Present and this poll.
    if (!startup && g.pending_present) ld_flush(LD_FLUSH_PRELOAD);
    if (!startup && !g.ready) {
        band_display_result(0, 0, available);
        return;
    }
    if (!startup) available = band_hdr_monitor(g.swap, &peak_nits);
    const int resize = next.width != g.output_width || next.height != g.output_height ||
                       next.hdr != g.output_hdr;
    const int pass = g.canvas_width != g.width || next.width != g.width || next.height != g.height || next.hdr;
    int ok = (!next.hdr || available) && (!pass || (band_open_output_source() &&
        band_scaled_pipeline(band_output_format(next.hdr), next.hdr)));
    u32 width = g.canvas_width, height = g.canvas_height;
    const u32 profile = next.reconstruction ? next.scaling_profile : 0;
    ID3D12Resource *pending[3] = {0};
    if (ok && next.reconstruction)
        ok = (g.motion_support & next.reconstruction) && band_allocate_motion() &&
             band_prepare_reconstruction(g.reconstruction, next.reconstruction, profile, &width, &height);
    const int replace_inputs = width != g.scene_width || height != g.scene_height;
    if (ok && profile && replace_inputs)
        ok = band_create_inputs(pending, width, height, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
    if (ok) {
        if (resize) ok = band_resize_output(next.width, next.height, next.hdr);
        if (ok && (next.fullscreen != g.output_fullscreen || (resize && !next.fullscreen)))
            ok = band_size_window(g.output_window, next.width, next.height, next.fullscreen);
        if (!ok && resize && !band_resize_output(g.output_width, g.output_height, g.output_hdr))
            g.ready = 0;
    }
    if (ok) {
        if (replace_inputs) {
            band_release_inputs(g.scene_inputs);
            memcpy(g.scene_inputs, pending, sizeof(pending));
            g.scene_width = width;
            g.scene_height = height;
            if (profile)
                for (u32 plane = 0; plane < 2; ++plane)
                    g.dev->lpVtbl->CreateShaderResourceView(g.dev, pending[plane], NULL,
                        srv_cpu(SRV_CPU_HEAP_SLOTS + 1 + plane));
        }
        if (next.reconstruction) band_commit_profile(g.reconstruction, profile, width, height);
        if (next.reconstruction != g.provider || profile != g.active_profile) {
            g.active_profile = profile;
            g.motion_observed = g.motion_playing = 0;
            g.motion_frames = 0;
            g.provider = next.reconstruction;
            fprintf(stderr, "[motion] provider=%u profile=%u raster=%ux%u\n", g.provider, profile, width, height);
            band_warm_reconstruction();
            if (!g.ready) {
                band_display_result(startup, 0, available);
                return;
            }
        }
        g.output_width = next.width;
        g.output_height = next.height;
        g.output_fullscreen = next.fullscreen;
        g.output_hdr = next.hdr;
        g.output_headroom = band_hdr_headroom(peak_nits);
        if (next.hdr) fprintf(stderr, "[display] HDR peak=%.1f nits headroom=%.3f\n",
                              peak_nits, g.output_headroom);
        g.output_sync = next.vsync;
        g.material_anisotropy = next.anisotropy;
        memcpy(g.scene_filters, next.scene_filters, sizeof(g.scene_filters));
        fprintf(stderr, "[display] sampler=%u aa=%.0f focus=%.0f gradients=%.0f\n",
                g.material_anisotropy, g.scene_filters[0], g.scene_filters[1], g.scene_filters[2]);
    }
    fprintf(stderr, "[display] output=%ux%u fullscreen=%u hdr=%u supported=%u vsync=%u applied=%d\n",
            g.output_width, g.output_height, g.output_fullscreen, g.output_hdr, available, g.output_sync, ok);
    if (!ok) band_release_inputs(pending);
    band_retire_reconstruction(g.reconstruction, g.provider);
    band_display_result(startup, ok, available);
}

#include "display_pass.h"
#include "performance_overlay.h"
