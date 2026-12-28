#pragma once
// Guest pitches, offsets and surface identities always use logical pixels.
typedef struct { u32 width, height; } BandCanvas;
typedef struct { u32 width, height, output_width, output_height; } BandSceneViewport;
_Static_assert(sizeof(BandCanvas) == 8, "Scene canvas ABI mismatch");
_Static_assert(sizeof(BandSceneViewport) == 16, "Scene viewport ABI mismatch");
extern BandCanvas band_scene_canvas(u32 width, u32 height, u32 movie_readback);
extern void band_scale_scissor(BandSceneViewport, D3D12_RECT *);

static int band_canvas_surface(u32 width, u32 height) {
    return g.canvas_width != g.width && width == g.width && height == g.height;
}

static BandCanvas band_canvas_extent(u32 width, u32 height) {
    if (band_canvas_surface(width, height)) return (BandCanvas){g.canvas_width, g.canvas_height};
    return (BandCanvas){width, height};
}

static int band_enlarged(const surface_t *surface) {
    return band_canvas_surface(surface->w, surface->h);
}

static D3D12_RECT band_canvas_rect(const surface_t *surface, u32 x, u32 y, u32 w, u32 h) {
    D3D12_RECT rect = {(LONG)x, (LONG)y, (LONG)(x + w), (LONG)(y + h)};
    if (band_enlarged(surface)) {
        const BandSceneViewport grid = {g.canvas_width, g.canvas_height, g.width, g.height};
        band_scale_scissor(grid, &rect);
    }
    return rect;
}

static void band_canvas_raster(D3D12_VIEWPORT *viewport, D3D12_RECT *scissor) {
    const BandSceneViewport grid = {g.canvas_width, g.canvas_height, g.width, g.height};
    viewport->Width *= (float)grid.width / grid.output_width;
    viewport->Height *= (float)grid.height / grid.output_height;
    band_scale_scissor(grid, scissor);
}

// A copy on a fractional grid may map to different source and destination
// widths. Only exact matches can use CopyTextureRegion.
static int band_map_copy(const surface_t *source, const surface_t *destination,
                         u32 *sx, u32 *sy, u32 *dx, u32 *dy, u32 *w, u32 *h) {
    if (!band_enlarged(source) && !band_enlarged(destination)) return 1;
    const D3D12_RECT from = band_canvas_rect(source, *sx, *sy, *w, *h);
    const D3D12_RECT to = band_canvas_rect(destination, *dx, *dy, *w, *h);
    if (from.right - from.left != to.right - to.left ||
        from.bottom - from.top != to.bottom - to.top) return 0;
    *sx = from.left;
    *sy = from.top;
    *dx = to.left;
    *dy = to.top;
    *w = from.right - from.left;
    *h = from.bottom - from.top;
    return 1;
}
