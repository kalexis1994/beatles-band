#pragma once

// Live Draw's copy path uses four-byte texels and locations local to one
// memory domain. Pass descriptors, never guest or GPU pointers, to Rust.
typedef struct BandSurface {
    uint64_t serial;
    uint32_t offset, pitch, width, height;
} BandSurface;
typedef struct BandView {
    int32_t slot;
    uint32_t x, y;
} BandView;
_Static_assert(sizeof(BandSurface) == 24 && sizeof(BandView) == 12, "Blit ABI mismatch");
_Static_assert(MAX_SURFACES <= 64, "Review the Rust surface limit for this SDK");
extern BandView band_select_view(const BandSurface *surfaces, uint32_t count,
                                 uint32_t address, uint32_t pitch, uint32_t width,
                                 uint32_t height, uint32_t source);

static int band_blit_view(uint32_t location, uint32_t address, uint32_t pitch,
                          uint32_t width, uint32_t height, enum BlitSide side,
                          uint32_t *x, uint32_t *y) {
    BandSurface surfaces[MAX_SURFACES] = {0};
    for (uint32_t i = 0; i < g.n_surfaces; ++i) {
        const surface_t *s = &g.surfaces[i];
        if (s->tex && s->location == location && ld_surface_texel_bytes(s->fmt) == 4)
            surfaces[i] = (BandSurface){s->last_write_serial, s->offset, s->pitch, s->w, s->h};
    }
    const BandView view = band_select_view(surfaces, g.n_surfaces, address, pitch,
                                           width, height, side == src_view);
    if (view.slot < 0) return -1;
    *x = view.x;
    *y = view.y;
    return view.slot;
}
