#pragma once
#include "panel_blend.h"

typedef struct BandPerformanceDisplay {
    u64 video_bytes;
    u32 width, height, pipelines, hdr, vsync, reserved;
} BandPerformanceDisplay;
_Static_assert(sizeof(BandPerformanceDisplay) == 32, "Performance display ABI mismatch");
extern _Bool band_performance_active(void);
extern PanelBounds band_performance_pixels(BandPerformanceDisplay display, u8 *destination, u32 capacity);
extern void band_performance_presented(u32 draws, float wait_ms);

static void band_draw_performance(u32 index) {
    g.performance_enabled = band_performance_active();
    if (!g.performance_enabled || !g.upload_mapped) return;
    if (g.performance_adapter && !(g_ld_frames % 30u)) {
        DXGI_QUERY_VIDEO_MEMORY_INFO info = {0};
        g.performance_adapter->lpVtbl->QueryVideoMemoryInfo(g.performance_adapter,
            0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &info);
        g.performance_video_bytes = info.CurrentUsage;
    }

    const u32 start = (g.upload_used + 511u) & ~511u;
    if (start >= UPLOAD_SIZE) return;
    const BandPerformanceDisplay display = {g.performance_video_bytes, g.output_width,
        g.output_height, g.n_psos, g.output_hdr, g.output_sync, 0};
    const PanelBounds bounds = band_performance_pixels(display, (u8 *)g.upload_mapped + start,
                                                       UPLOAD_SIZE - start);
    if (!bounds.width || !bounds.height || bounds.width > display.width ||
        bounds.height > display.height || bounds.left > display.width - bounds.width ||
        bounds.top > display.height - bounds.height) return;
    const u64 bytes = (u64)bounds.width * bounds.height * 4;
    if (bytes > UPLOAD_SIZE - start) return;
    g.upload_used = start + (u32)bytes;

    // Paint only on the completed swap chain image. Guest copies, menu
    // highlights and subsequent post-processing cannot sample the panel.
    D3D12_RESOURCE_BARRIER barrier = {0};
    barrier.Transition.pResource = g.backbuf[index];
    barrier.Transition.StateBefore = D3D12_RESOURCE_STATE_PRESENT;
    barrier.Transition.StateAfter = D3D12_RESOURCE_STATE_RENDER_TARGET;
    g.list->lpVtbl->ResourceBarrier(g.list, 1, &barrier);
    g.bound_scene_pipeline = NULL;
    const u64 pixels = g.upload->lpVtbl->GetGPUVirtualAddress(g.upload) + start;
    band_blend_panel(g.dev, g.list, rtv_handle(index), band_output_format(g.output_hdr),
                     pixels, bounds, bounds, 1.f, g.output_hdr);
    barrier.Transition.StateBefore = D3D12_RESOURCE_STATE_RENDER_TARGET;
    barrier.Transition.StateAfter = D3D12_RESOURCE_STATE_PRESENT;
    g.list->lpVtbl->ResourceBarrier(g.list, 1, &barrier);
}

static void band_measure_performance(void) {
    const u64 draws = g_ld_stats.groups_executed;
    if (g.performance_enabled && g.performance_frequency.QuadPart > 0)
        band_performance_presented((u32)(draws - g.performance_last_draws),
            (float)(1000.0 * g.performance_wait / g.performance_frequency.QuadPart));
    g.performance_last_draws = draws;
    g.performance_wait = 0;
}
