#pragma once

typedef struct BandPresentation {
    uint64_t serial;
    uint32_t frame, request, buffer;
} BandPresentation;
_Static_assert(sizeof(BandPresentation) == 24, "Presentation ABI mismatch");
extern uint32_t cellGcm_flip_request_count(void);
extern uint32_t band_is_repeat(BandPresentation current);
extern void band_record_present(BandPresentation current);
extern void band_draw_selector(uint32_t buffer);
void band_present_clock(uint32_t buffer);

// Only coalesce the frame clock's two notifications. FIFO callbacks and
// movie frames keep their original presentation and synchronization paths.
void band_present_clock(uint32_t buffer) {
    BandPresentation current = {
        g.surface_write_serial, g_ld_frames, cellGcm_flip_request_count(), buffer
    };
    if (g.ready && !g_ld_movie_mode && band_is_repeat(current)) return;
    band_draw_selector(buffer);
    rsx_live_draw_present(buffer);
    if (g.ready && !g_ld_movie_mode && current.frame != g_ld_frames) {
        current.frame = g_ld_frames;
        current.serial = g.surface_write_serial;
        band_record_present(current);
    }
}
