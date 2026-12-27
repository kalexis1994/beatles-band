#pragma once
#include <stddef.h>
#include <stdint.h>

typedef struct BandShaderOptions {
    uint32_t stage, control, texture_mask, branch_base, branch_bits;
} BandShaderOptions;

typedef int (*BandTranslator)(const BandShaderOptions *, const uint8_t *, uint32_t,
                              char *, uint32_t, uint32_t *);
#ifdef __cplusplus
extern "C" {
#endif
void *band_open_translations(void);
void *band_compile_pixel_locals(const char *source, size_t length,
                                void *(*compile)(const char *, size_t));
void band_close_translations(void *session);
int band_translate_stage(void *session, const BandShaderOptions *options, const uint8_t *code,
                         uint32_t size, char *output, uint32_t capacity, uint32_t *constants,
                         BandTranslator translate);
int band_translate_fragment(void *session, const uint8_t *code, uint32_t size, uint32_t control,
                            uint32_t cube_mask, char *output, uint32_t capacity, uint32_t *count);
#ifdef __cplusplus
}
#endif
