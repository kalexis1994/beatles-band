#include "spu_context.h"
#include <stdbool.h>

extern void band_process_effect_ce4a(spu_context *ctx);
extern void band_process_effect_a9c7(spu_context *ctx);

enum {
    PROCESS_OFFSET = 0x218,
    PROCESS_RETURN = 0x4128,
    FIRST_SLOT = 0x36600,
    SECOND_SLOT = 0x37b80,
};

typedef struct {
    uint32_t header[4];
    void (*process)(spu_context *);
} MixerEffect;

// Both slots can be reused by different images. Identify the loaded image
// at the time of the call, independently of its placement in local store.
static const MixerEffect effects[] = {
    {{0x432e0c02, 0x42bdd682, 0x43206b02, 0x43f55b82}, band_process_effect_ce4a},
    {{0x4262a802, 0x4377b282, 0x4259fb02, 0x4365ed82}, band_process_effect_a9c7},
};

static bool matches_effect(const spu_context *ctx, uint32_t base, const MixerEffect *effect) {
    for (unsigned i = 0; i < 4; ++i)
        if (spu_ls_read32(ctx, base + i * 4) != effect->header[i])
            return false;
    return true;
}

bool band_run_mixer_effect(spu_context *ctx) {
    const uint32_t base = ctx->pc - PROCESS_OFFSET;
    if ((base != FIRST_SLOT && base != SECOND_SLOT) || ctx->gpr[0]._u32[0] != PROCESS_RETURN ||
        spu_ls_read32(ctx, ctx->pc) != 0x3401c2b2)
        return false;

    for (unsigned i = 0; i < sizeof effects / sizeof effects[0]; ++i) {
        if (!matches_effect(ctx, base, &effects[i]))
            continue;
        const int32_t previous_delta = ctx->reloc_delta;
        ctx->reloc_delta = (int32_t)base;
        effects[i].process(ctx);
        ctx->reloc_delta = previous_delta;
        return true;
    }
    return false;
}
