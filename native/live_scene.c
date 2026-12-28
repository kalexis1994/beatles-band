// Only the renderer thread may borrow these surfaces and the upload ring.
#include <stdint.h>
#include "rsx_vertex_compact.h"
#include "vertex_remap.h"
#include "interleaved_vertices.h"
#include "shader_translation.h"
extern u64 band_texture_fingerprint(const u8 *source, u32 bytes);
extern u64 band_fragment_key(const rsx_dispatch *rsx, const u8 *code, u32 size, u64 seed,
                             u32 sampled_units);
enum BlitSide { dst_view, src_view };
static uint32_t band_allocate_copy_target(int source, uint32_t address, uint32_t location,
                                          uint32_t destination, uint32_t pitch,
                                          uint32_t width, uint32_t height);
static int band_blit_view(uint32_t location, uint32_t address, uint32_t pitch,
                          uint32_t width, uint32_t height, enum BlitSide side,
                          uint32_t *x, uint32_t *y);
#define rsx_vertex_remap_build band_vertex_remap
#include "band_live_draw.inc"
#undef rsx_vertex_remap_build
#include "panel_blend.h"
#include "blit_view.h"
#include "display_clock.h"

_Static_assert(RSX_FP_MAX_INLINE_CONSTANTS == 2048u, "Review the Rust fragment constant limit");
extern uint32_t band_decodes_depth(const uint32_t (*values)[4], uint32_t count);
int band_has_depth_view(const rsx_dsp_texture *texture);

// Only completed depth passes can be sampled. The same guest addresses
// are also used by ordinary color targets and by the active depth pass.
int band_has_depth_view(const rsx_dsp_texture *texture) {
    if (!texture->enabled || texture->cubemap || texture->dimension != 2 ||
        texture->format != (TEX_FMT_A8R8G8B8 | TEX_FMT_LINEAR) ||
        texture->remap != 0xaa93 || texture->mipmaps != 1 ||
        !band_decodes_depth(g.fp_constants.values, g.fp_constants.count))
        return 0;
    rsx_dsp_surface pass;
    rsx_dsp_get_surface(&g.rsx, &pass);
    if (texture->location == pass.zeta_location && texture->offset == pass.zeta_offset)
        return 0;
    for (u32 i = 0; i < g.n_zdepths; ++i) {
        const zdepth_t *depth = &g.zdepths[i];
        if (texture->location == depth->location && texture->offset == depth->offset)
            return depth->snapshot && (depth->had_write || depth->snapshot_valid) &&
                   texture->width == depth->snapshot_w && texture->height == depth->snapshot_h;
    }
    return 0;
}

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
    // The panel can replace the root signature and dynamic raster state.
    g.bound_scene_pipeline = NULL;
    const D3D12_RECT rect = band_canvas_rect(surface, panel.left, panel.top, panel.width, panel.height);
    const PanelBounds destination = {rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top};
    if (band_blend_panel(g.dev, g.list, rtv_handle(LD_SWAP_BUFFERS + index),
                         surface->fmt, pixels, panel, destination, opacity, 0)) {
        ld_surface_note_write(index, LD_SURFACE_WRITE_COPY);
        band_panel_record_write(index, texture, surface->last_write_serial);
    }
}
