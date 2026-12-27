// Like the pad adapter, compile the unmodified SDK implementation once.
// Only its flip thread may reserve bytes in the current D3D12 upload ring.
#include "rsx_live_draw.c"
#include "panel_blend.h"

extern float band_selector_rgba(u8 *destination, u32 capacity, u32 width, u32 height);
extern u32 band_panel_composited(u32 slot, uintptr_t texture, u64 serial);
extern void band_panel_record_write(u32 slot, uintptr_t texture, u64 serial);

static surface_t *display_surface(u32 buffer) {
    if (buffer >= 8) return NULL;
    const display_buffer_t *display = &g.display_buffers[buffer];
    if (display->valid) {
        for (u32 i = 0; i < g.n_surfaces; ++i) {
            surface_t *surface = &g.surfaces[i];
            if (surface->location == display->location && surface->offset == display->offset)
                return surface;
        }
        if (display->resolve_src && display->resolve_src <= g.n_surfaces)
            return &g.surfaces[display->resolve_src - 1];
    }
    const u32 current = current_surface();
    return current < g.n_surfaces ? &g.surfaces[current] : NULL;
}

void band_draw_selector(u32 buffer) {
    if (!g.ready || g_ld_movie_mode || !g.upload_mapped) return;
    surface_t *surface = display_surface(buffer);
    if (!surface || !surface->tex || surface->w != 1920 || surface->h != 1080) return;
    const u32 index = (u32)(surface - g.surfaces);
    const uintptr_t texture = (uintptr_t)surface->tex;
    if (band_panel_composited(index, texture, surface->last_write_serial)) return;

    // The stage supplies role indicators or per-seat handedness prompts.
    // All untouched pixels retain the native scene.
    const PanelBounds panel = band_selector_bounds();
    if (!panel.width || panel.width > surface->w || panel.left > surface->w - panel.width ||
        !panel.height || panel.height > surface->h || panel.top > surface->h - panel.height)
        return;
    const u32 bytes = panel.width * panel.height * 4;
    const u32 start = (g.upload_used + 511u) & ~511u;
    if (start > UPLOAD_SIZE - bytes) return;
    const float opacity = band_selector_rgba(g.upload_mapped + start, bytes, panel.width, panel.height);
    if (!(opacity > 0.0f)) return;
    g.upload_used = start + bytes;
    const D3D12_GPU_VIRTUAL_ADDRESS pixels = g.upload->lpVtbl->GetGPUVirtualAddress(g.upload) + start;
    if (band_blend_panel(g.dev, g.list, rtv_handle(LD_SWAP_BUFFERS + index),
                         surface->fmt, pixels, panel, opacity)) {
        ld_surface_note_write(index, LD_SURFACE_WRITE_COPY);
        band_panel_record_write(index, texture, surface->last_write_serial);
    }
}
