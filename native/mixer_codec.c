#include "spu_context.h"
#include <stdbool.h>
#include <stdio.h>

extern bool band_run_mixer_effect(spu_context *ctx);
extern uint32_t band_decode_mp3(uint32_t stream, bool reset, const uint8_t *input, size_t length,
                                uint8_t *planes);

// Local-store layout of the BLES00532 Multistream mixer.
enum {
    MIXER_IMAGE = 491935361,
    CODEC_ENTRY = 0x19f00,
    PCM_PLANES = 0x2bf00,
    INPUT_START = 0x31f00,
    INPUT_END = 0x33700,
    RESET_FLAG = 0x36618,
};

static bool missing_mp3_call(const spu_context *ctx) {
    const uint32_t link = ctx->gpr[0]._u32[0];
    const uint32_t stack = ctx->gpr[1]._u32[0];
    return ctx->image_id == MIXER_IMAGE && ctx->pc == CODEC_ENTRY &&
           (link == 0x6e44 || link == 0x6ec4) && ctx->drain_ret_pc == link && stack >= INPUT_END &&
           stack <= SPU_LS_MASK - 67 && (stack & 15) == 0 && ctx->gpr[4]._u32[0] == stack + 32 &&
           ctx->gpr[5]._u32[0] == stack + 48 && ctx->gpr[115]._u32[0] == stack + 64 &&
           ctx->gpr[6]._u32[0] == PCM_PLANES && ctx->gpr[9]._u32[0] == INPUT_END &&
           ctx->gpr[12]._u32[0] == RESET_FLAG && spu_ls_read32(ctx, CODEC_ENTRY) == 0;
}

void band_mixer_branch(spu_context *ctx) {
    if (ctx->image_id == MIXER_IMAGE && band_run_mixer_effect(ctx))
        return;
    if (!missing_mp3_call(ctx)) {
        __attribute__((musttail)) return spu_indirect_branch(ctx);
    }
    static _Thread_local bool reported;
    if (!reported) {
        fprintf(stderr, "[mixer] Using native MP3 decoder for missing flashMP3.pic\n");
        reported = true;
    }

    // The first DMA destination identifies the stream across successive windows.
    const uint32_t source = ctx->gpr[3]._u32[0];
    const uint32_t stream = spu_ls_read32(ctx, ctx->gpr[115]._u32[0]);
    const bool reset = spu_ls_read32(ctx, RESET_FLAG) != 0;
    uint32_t result = 0;
    if (source >= INPUT_START && source < INPUT_END) {
        result = band_decode_mp3(stream, reset, ctx->ls + source, INPUT_END - source,
                                 ctx->ls + PCM_PLANES);
    }

    const uint32_t consumed = result >> 16;
    const uint32_t produced = result & 0xffff;
    spu_ls_write32(ctx, ctx->gpr[4]._u32[0], consumed);
    spu_ls_write32(ctx, ctx->gpr[5]._u32[0], produced);
    spu_ls_write32(ctx, RESET_FLAG, 0);
    // r3 returns the PCM address, zero for buffering, or -1 for invalid input.
    ctx->gpr[3]._u32[0] = produced ? PCM_PLANES : consumed ? 0 : UINT32_MAX;
    ctx->pc = ctx->gpr[0]._u32[0];
}
