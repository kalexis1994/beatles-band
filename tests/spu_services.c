#include "spu_context.h"
#include "cellSpurs.h"
#include <assert.h>
#include <stdbool.h>
#include <string.h>

void band_mixer_branch(spu_context *ctx);
uint32_t band_decode_mp3(uint32_t, bool, const uint8_t *, size_t, uint8_t *);
s32 cellSpursQueuePushBody(u64, u64, u32);
s32 cellSpursQueuePopBody(u64, u64, u32, u32);

static unsigned fallback_calls, notifications, signals;
static unsigned processed_effect;
static bool locked;
static uint8_t memory[0x80000];
uint8_t *vm_base = memory;
void spu_indirect_branch(spu_context *ctx) { fallback_calls++; }
void band_process_effect_ce4a(spu_context *ctx) {
    assert(ctx->reloc_delta == 0x36600);
    processed_effect = 1;
    ctx->pc = ctx->gpr[0]._u32[0];
}
void band_process_effect_a9c7(spu_context *ctx) {
    assert(ctx->reloc_delta == 0x37b80);
    processed_effect = 2;
    ctx->pc = ctx->gpr[0]._u32[0];
}
void band_process_effect_84a3(spu_context *ctx) {
    assert(ctx->reloc_delta == 0x36600);
    processed_effect = 3;
    ctx->pc = ctx->gpr[0]._u32[0];
}
void band_process_effect_877a(spu_context *ctx) {
    assert(ctx->reloc_delta == 0x37b80);
    processed_effect = 4;
    ctx->pc = ctx->gpr[0]._u32[0];
}
void band_process_effect_5051(spu_context *ctx) {
    assert(ctx->reloc_delta == 0x36600 - 0x80);
    processed_effect = 5;
    ctx->pc = ctx->gpr[0]._u32[0];
}
void spu_lockline_lock(void) {
    assert(!locked);
    locked = true;
}
void spu_lockline_unlock(void) {
    assert(locked);
    locked = false;
}
void spu_coh_notify_write(uint32_t ea) {
    assert(locked && ea == 0x100);
    notifications++;
}
void spu_taskset_signal_task(uint32_t taskset, uint32_t id) {
    assert(!locked && taskset == 0x800 && id == 0);
    signals++;
}
s32 sdk_queue_push(u64 queue, u64 data, u32 blocking) { return -1; }
s32 sdk_queue_pop(u64 queue, u64 data, u32 peek, u32 blocking) { return -2; }

static void test_queue(void) {
    uint8_t *line = memory + 0x100;
    assert(cellSpursQueuePushBody(0x100, 0x2000, 0) == -1);
    line[10] = 0x10;
    line[11] = 0x80;
    line[15] = 100;
    line[22] = 0x50;
    line[31] = 2;
    line[0x20] = 1;
    line[0x76] = 8;
    memset(memory + 0x2000, 0xab, 0x1080);
    assert(cellSpursQueuePushBody(0x100, 0x2000, 0) == CELL_OK);
    assert(!memcmp(memory + 0x5000, memory + 0x2000, 0x1080));
    assert(line[7] == 1 && signals == 1 && notifications == 1);

    line[31] = 1;
    line[0x30] = 1;
    memset(memory + 0x2000, 0, 0x1080);
    assert(cellSpursQueuePopBody(0x100, 0x2000, 1, 0) == CELL_OK);
    assert(!memcmp(memory + 0x5000, memory + 0x2000, 0x1080));
    assert(line[3] == 0 && signals == 1 && notifications == 1);
    assert(cellSpursQueuePopBody(0x100, 0x2000, 0, 0) == CELL_OK);
    assert(line[3] == 1 && signals == 2 && notifications == 2);
    // The stream checks AGAIN for both the next peek and a full input queue.
    memset(memory + 0x2000, 0xcd, 0x1080);
    assert(cellSpursQueuePopBody(0x100, 0x2000, 1, 0) == (s32)CELL_SPURS_TASK_ERROR_AGAIN);
    assert(cellSpursQueuePopBody(0x100, 0x2000, 0, 0) == (s32)CELL_SPURS_TASK_ERROR_AGAIN);
    assert(memory[0x2000] == 0xcd && line[3] == 1);
    line[31] = 2;
    line[7] = 101;
    assert(cellSpursQueuePushBody(0x100, 0x2000, 0) == (s32)CELL_SPURS_TASK_ERROR_AGAIN);
    assert(line[7] == 101 && memory[0x6080] == 0);
    assert(!locked && signals == 2 && notifications == 2);
    assert(_cellSpursSendSignal(NULL, 0) == CELL_OK && signals == 2);
    assert(_cellSpursSendSignal((void *)0x800, 0) == CELL_OK && signals == 3);
}

static void test_relocated_effects(void) {
    static spu_context ctx;
    ctx.ls = memory;
    ctx.image_id = 491935361;
    ctx.gpr[0]._u32[0] = 0x4128;
    ctx.reloc_delta = -128;
    const uint32_t headers[][4] = {
        {0x432e0c02, 0x42bdd682, 0x43206b02, 0x43f55b82},
        {0x4262a802, 0x4377b282, 0x4259fb02, 0x4365ed82},
        {0x42647602, 0x42732a82, 0x43aa0b02, 0x42d32982},
        {0x43fd3802, 0x426d2082, 0x42179b02, 0x43719582},
        {0x43978a02, 0x42f73282, 0x428f1702, 0x43544782},
    };
    const uint32_t offsets[] = {0x218, 0x218, 0x148, 0x230, 0xeb8};
    const uint32_t instructions[] = {0x3401c2b2, 0x3401c2b2, 0x1403c30a, 0x40834834, 0x4080162e};
    const unsigned previous_fallbacks = fallback_calls;
    for (unsigned i = 0; i < sizeof offsets / sizeof offsets[0]; ++i) {
        const uint32_t base = i % 2 == 0 ? 0x36600 : 0x37b80;
        ctx.pc = base + offsets[i];
        spu_ls_write32(&ctx, ctx.pc, instructions[i]);
        for (unsigned word = 0; word < 4; ++word)
            spu_ls_write32(&ctx, base + word * 4, headers[i][word]);
        band_mixer_branch(&ctx);
        assert(processed_effect == i + 1 && ctx.pc == 0x4128 && ctx.reloc_delta == -128);

        // The loader can overwrite a slot between two consecutive calls.
        ctx.pc = base + offsets[i];
        spu_ls_write32(&ctx, base + 12, 0);
        band_mixer_branch(&ctx);
        assert(fallback_calls == previous_fallbacks + i + 1);
        assert(ctx.pc == base + offsets[i] && ctx.reloc_delta == -128);
    }
}

static void test_mixer(void) {
    static spu_context ctx;
    ctx.ls = memory;
    ctx.image_id = 491935361;
    ctx.pc = 0x19f00;
    ctx.gpr[0]._u32[0] = ctx.drain_ret_pc = 0x6e44;
    ctx.gpr[1]._u32[0] = 0x3f980;
    ctx.gpr[3]._u32[0] = 0x31f00;
    ctx.gpr[4]._u32[0] = 0x3f9a0;
    ctx.gpr[5]._u32[0] = 0x3f9b0;
    ctx.gpr[6]._u32[0] = 0x2bf00;
    ctx.gpr[9]._u32[0] = 0x33700;
    ctx.gpr[12]._u32[0] = 0x36618;
    ctx.gpr[115]._u32[0] = 0x3f9c0;
    spu_ls_write32(&ctx, 0x19f00, 1);
    band_mixer_branch(&ctx);
    assert(fallback_calls == 1);
    spu_ls_write32(&ctx, 0x19f00, 0);
    spu_ls_write32(&ctx, 0x36618, 1);
    spu_ls_write32(&ctx, 0x31f00, 0xfff392c0);
    memset(memory + 0x2beff, 0xab, 0x2002);
    assert(!band_decode_mp3(0, false, NULL, 262, memory));
    assert(!band_decode_mp3(0, false, memory, 262, NULL));
    assert(!band_decode_mp3(0, false, memory, 0x1801, memory + 0x2bf00));
    band_mixer_branch(&ctx);
    assert(ctx.pc == 0x6e44 && ctx.gpr[3]._u32[0] == 0x2bf00);
    assert(spu_ls_read32(&ctx, 0x3f9a0) == 262);
    assert(spu_ls_read32(&ctx, 0x3f9b0) == 1152);
    assert(spu_ls_read32(&ctx, 0x36618) == 0);
    assert(memory[0x2beff] == 0xab && memory[0x2df00] == 0xab);
    ctx.pc = 0x19f00;
    ctx.gpr[0]._u32[0] = ctx.drain_ret_pc = 0x6ec4;
    ctx.gpr[3]._u32[0] = 0x336ff;
    band_mixer_branch(&ctx);
    assert(ctx.pc == 0x6ec4 && ctx.gpr[3]._u32[0] == UINT32_MAX);
    assert(spu_ls_read32(&ctx, 0x3f9a0) == 0 && spu_ls_read32(&ctx, 0x3f9b0) == 0);
}

int main(void) {
    test_queue();
    test_mixer();
    test_relocated_effects();
    return 0;
}
