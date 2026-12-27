#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif
uint32_t band_controller_profile(const uint8_t *source, size_t bytes);
bool band_vector_shader(uint32_t profile, char *output, size_t capacity);
#ifdef __cplusplus
}
#endif

enum { BAND_FONT_BYTES = 512 * 512 };

// Reject unrelated materials before resolving a guest pointer. Both
// renderers verify the actual font bytes before choosing a shader.
static inline bool band_font_candidate(const rsx_dsp_texture *t) {
    return t->enabled && t->location == 0 && !t->cubemap &&
           t->format == 0x88 && t->width == 512 && t->height == 512 &&
           t->mipmaps == 6 && t->remap == 0xaae4 &&
           t->offset <= 0x10000000u - BAND_FONT_BYTES;
}
