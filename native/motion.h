#pragma once
#include "motion_capture.h"
#include "scene_resolution.h"
#define BAND_COLOR_AND_MOTION 3u
#define BAND_GEOMETRY 1u
#define BAND_FOCUS 2u
extern void band_reconstruction_failed(u32 provider);
extern void *band_create_history(void);
extern void band_drop_history(void *);
extern u32 band_advance_history(void *, _Bool, _Bool, BandSceneViewport, float *);
extern _Bool band_motion_surface(void *, u64, u64, _Bool);
extern void band_record_geometry(void *, u64, u64, const void *, u32, const u64 *, const void *, u32, void *, u32, u32);
extern _Bool band_motion_shaders(char *, char *, size_t);
extern _Bool band_focus_composite(const char *, size_t);
extern struct BandReconstruction *band_open_reconstruction(ID3D12Device *, u32, u32, u32 *);
extern void band_close_reconstruction(struct BandReconstruction *);
extern _Bool band_prepare_reconstruction(struct BandReconstruction *, u32, u32, u32 *, u32 *);
extern void band_commit_profile(struct BandReconstruction *, u32, u32, u32);
extern void band_retire_reconstruction(struct BandReconstruction *, u32);
extern _Bool band_dispatch_reconstruction(struct BandReconstruction *, u32, ID3D12GraphicsCommandList *,
                                         ID3D12Resource **, const float *, float, _Bool);

static D3D12_CPU_DESCRIPTOR_HANDLE band_velocity_rtv(void) {
    return rtv_handle(LD_SWAP_BUFFERS + 2 * MAX_SURFACES);
}

static int band_allocate_motion(void) {
    if (g.velocity && g.reconstructed) return 1;
    D3D12_HEAP_PROPERTIES heap = {0};
    heap.Type = D3D12_HEAP_TYPE_DEFAULT;
    D3D12_RESOURCE_DESC desc = {0};
    desc.Dimension = D3D12_RESOURCE_DIMENSION_TEXTURE2D;
    desc.Width = g.canvas_width;
    desc.Height = g.canvas_height;
    desc.DepthOrArraySize = desc.MipLevels = desc.SampleDesc.Count = 1;
    desc.Format = DXGI_FORMAT_R16G16_FLOAT;
    desc.Flags = D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
    D3D12_CLEAR_VALUE clear = {0};
    clear.Format = desc.Format;
    if (!g.velocity && FAILED(g.dev->lpVtbl->CreateCommittedResource(g.dev, &heap,
        D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_RENDER_TARGET, &clear,
        &IID_ID3D12Resource, (void**)&g.velocity))) return 0;
    g.dev->lpVtbl->CreateRenderTargetView(g.dev, g.velocity, NULL, band_velocity_rtv());
    desc.Format = DXGI_FORMAT_R16G16B16A16_FLOAT;
    desc.Flags = D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
    if (FAILED(g.dev->lpVtbl->CreateCommittedResource(g.dev, &heap, D3D12_HEAP_FLAG_NONE,
        &desc, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, NULL,
        &IID_ID3D12Resource, (void**)&g.reconstructed))) return 0;
    g.dev->lpVtbl->CreateShaderResourceView(g.dev, g.reconstructed, NULL, srv_cpu(SRV_CPU_HEAP_SLOTS));
    g.motion_trace = getenv("BAND_MOTION_TRACE") != NULL;
    g.motion_history = band_create_history();
    return 1;
}

static int band_geometry_pass(const rsx_dsp_surface *pass) {
    return !g.motion_observed && pass->clip_w == g.width && pass->clip_h == g.height &&
        band_motion_surface(g.motion_history, ((u64)pass->color_location[0] << 32) | pass->color_offset[0],
                            ((u64)pass->zeta_location << 32) | pass->zeta_offset, 0);
}

static void band_finish_motion(void) {
    if (!g.motion_history) return;
    band_read_velocity_sample();
    const int playing = g.ready && g.provider && band_hdr_playing(g.motion_playing);
    const int continuous = playing && g.motion_playing && g.motion_observed && g.motion_written;
    const u32 matched = band_advance_history(g.motion_history, playing && g.motion_observed, continuous, band_scene_viewport(), g.motion_jitter);
    if (g.motion_observed && g.motion_written && (g.motion_frames < 4 || !(g.motion_frames % 240)))
        fprintf(stderr, "[motion] frame=%u draws=%u matched=%u scaled=%u\n", g.motion_frames, g.motion_draws, matched, g.scaled_draws);
    if (!continuous) g.motion_frames = 0;
    g.motion_playing = playing;
    g.scaled_draws = g.scene_slots[0] = g.scene_slots[1] = 0;
    g.motion_draws = g.motion_observed = g.motion_written = 0;
}

static void band_reconstruct_scene(u32 *slots, u32 constant_offset) {
    const u32 color = slots[6] - SRV_SURFACE_BASE;
    const u32 depth = slots[9] - SRV_ZDEPTH_BASE;
    if (color >= g.n_surfaces || depth >= g.n_zdepths) return;
    zdepth_t *z = &g.zdepths[depth];
    if (!z->snapshot || !z->snapshot_valid || z->snapshot_w != g.width || z->snapshot_h != g.height ||
        g.surfaces[color].w != g.width || g.surfaces[color].h != g.height ||
        g.surfaces[color].fmt != DXGI_FORMAT_R8G8B8A8_UNORM) return;
    const int same = band_motion_surface(g.motion_history,
        ((u64)g.surfaces[color].location << 32) | g.surfaces[color].offset,
        ((u64)z->location << 32) | z->offset, 1);
    g.motion_observed = 1;
    if (!same || !g.motion_written || (g.active_profile &&
        (!g.scaled_draws || slots[6] != g.scene_slots[0] || slots[9] != g.scene_slots[1] ||
         g.input_dirty[0] || g.input_dirty[1]))) {
        g.motion_written = 0;
        return;
    }
    ID3D12Resource *resources[] = {g.surfaces[color].tex, z->snapshot, g.velocity, g.reconstructed};
    if (g.active_profile) {
        band_copy_input(2, g.velocity);
        memcpy(resources, g.scene_inputs, sizeof(g.scene_inputs));
    }
    D3D12_RESOURCE_BARRIER transitions[4] = {0};
    for (int i = 0; i < 4; ++i) {
        D3D12_RESOURCE_TRANSITION_BARRIER *t = &transitions[i].Transition;
        t->pResource = resources[i];
        t->Subresource = D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
        t->StateBefore = i == 2 && !g.active_profile ? D3D12_RESOURCE_STATE_RENDER_TARGET : D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
        t->StateAfter = i == 3 ? D3D12_RESOURCE_STATE_UNORDERED_ACCESS : D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
    }
    band_copy_velocity_sample();
    LARGE_INTEGER now, frequency;
    QueryPerformanceCounter(&now);
    QueryPerformanceFrequency(&frequency);
    float elapsed = (float)((now.QuadPart - g.motion_time.QuadPart) * 1000.0 / frequency.QuadPart);
    g.motion_time = now;
    const int reset = !g.motion_frames || elapsed > 100.0f;
    g.list->lpVtbl->ResourceBarrier(g.list, 4, transitions);
    const int success = band_dispatch_reconstruction(g.reconstruction, g.provider, g.list,
        resources, g.motion_jitter, reset ? 16.667f : elapsed, reset);
    g.bound_scene_pipeline = NULL;
    for (int i = 0; i < 4; ++i) {
        D3D12_RESOURCE_TRANSITION_BARRIER *t = &transitions[i].Transition;
        D3D12_RESOURCE_STATES before = t->StateBefore;
        t->StateBefore = t->StateAfter;
        t->StateAfter = before;
    }
    g.list->lpVtbl->ResourceBarrier(g.list, 4, transitions);
    if (!success) {
        fprintf(stderr, "[motion] Reconstruction failed, restoring guest composite\n");
        g.motion_support &= ~g.provider;
        band_reconstruction_failed(g.provider);
        g.motion_playing = 0;
        g.provider = 0;
        return;
    }
    ++g.motion_frames;
    slots[6] = SRV_CPU_HEAP_SLOTS;
    // The ordinary AA filter remains available for unrecognized shots.
    const u32 count = g.fp_constants.count ? g.fp_constants.count : 1;
    memset(g.ps_cb_mapped + constant_offset + count * 16 + sizeof(float), 0, sizeof(float));
}
