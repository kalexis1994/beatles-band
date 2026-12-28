#include "spu_context.h"
#include <stdbool.h>

extern void band_process_effect_ce4a(spu_context *ctx);
extern void band_process_effect_a9c7(spu_context *ctx);

extern void band_process_effect_84a3(spu_context *ctx);
extern void band_process_effect_877a(spu_context *ctx);
extern void band_process_effect_5051(spu_context *ctx);

enum {
    PROCESS_RETURN = 0x4128,
    FIRST_SLOT = 0x36600,
    SECOND_SLOT = 0x37b80,
};

typedef struct {
    uint32_t header[4];
    uint32_t load_address;
    uint32_t entry_offset;
    uint32_t first_instruction;
    void (*process)(spu_context *);
} MixerEffect;

// Both slots can be reused by different images. Identify the loaded image
// at the time of the call, independently of its placement in local store.
static const MixerEffect effects[] = {
    {{0x432e0c02, 0x42bdd682, 0x43206b02, 0x43f55b82}, 0, 0x218, 0x3401c2b2, band_process_effect_ce4a},
    {{0x4262a802, 0x4377b282, 0x4259fb02, 0x4365ed82}, 0, 0x218, 0x3401c2b2, band_process_effect_a9c7},
    {{0x42647602, 0x42732a82, 0x43aa0b02, 0x42d32982}, 0, 0x148, 0x1403c30a, band_process_effect_84a3},
    {{0x43fd3802, 0x426d2082, 0x42179b02, 0x43719582}, 0, 0x230, 0x40834834, band_process_effect_877a},
    {{0x43978a02, 0x42f73282, 0x428f1702, 0x43544782}, 0x80, 0xeb8, 0x4080162e, band_process_effect_5051},
};

static bool matches_effect(const spu_context *ctx, uint32_t base, const MixerEffect *effect) {
    for (unsigned i = 0; i < 4; ++i)
        if (spu_ls_read32(ctx, base + i * 4) != effect->header[i])
            return false;
    return true;
}

bool band_run_mixer_effect(spu_context *ctx) {
    if (ctx->gpr[0]._u32[0] != PROCESS_RETURN)
        return false;

    for (unsigned i = 0; i < sizeof effects / sizeof effects[0]; ++i) {
        const MixerEffect *effect = &effects[i];
        const uint32_t base = ctx->pc - effect->entry_offset;
        if ((base != FIRST_SLOT && base != SECOND_SLOT) ||
            spu_ls_read32(ctx, ctx->pc) != effect->first_instruction ||
            !matches_effect(ctx, base, effect))
            continue;
        const int32_t previous_delta = ctx->reloc_delta;
        // Relocation is relative to the ELF's load address, which can be nonzero.
        ctx->reloc_delta = (int32_t)(base - effect->load_address);
        effects[i].process(ctx);
        ctx->reloc_delta = previous_delta;
        return true;
    }
    return false;
}
