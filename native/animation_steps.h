#pragma once
#include "ppu_stage_abi.h"

// The PPU thread lends the address space only during a synchronous query.
using AnimationRead = uint32_t (*)(uint32_t);
extern "C" unsigned band_scene_span(unsigned counter, unsigned rate, unsigned span);
static inline uint32_t band_animation_word(uint32_t address) {
    return vm_read32(address);
}
extern "C" double band_tail_fade_step(double step, AnimationRead read);
extern "C" double band_tail_weight(double weight, double elapsed_seconds);
extern "C" unsigned band_strand_steps(unsigned object, AnimationRead read);
extern "C" unsigned band_camera_steps(unsigned object, AnimationRead read);
extern "C" unsigned band_flare_progress(unsigned object, unsigned current, unsigned next,
                                         unsigned maximum, AnimationRead read);

// Simulate is a tail call in CharHair::Poll. The original zero-time branch
// places bones from the existing points without integrating another step.
static inline void band_place_strands(ppu_context *ctx) {
    const auto object = ctx->gpr[3];
    const auto rate = ctx->fpr[1];
    const auto steps = band_strand_steps(static_cast<unsigned>(object), band_animation_word);
    for (unsigned i = 1; i < steps; ++i) {
        func_00322EF0(ctx);
        DRAIN_TRAMPOLINE(ctx);
        ctx->gpr[3] = object;
        ctx->fpr[1] = rate;
    }
    g_trampoline_fn = reinterpret_cast<void (*)(void*)>(steps ? func_00322EF0 : func_00321940);
}

// The camera spring consumes r3, r6-r8 and f1-f2. Replaying a step must
// restore those arguments, including the two output pointers.
using CameraStep = void (*)(ppu_context*, bool);
static inline void band_update_camera(ppu_context *ctx, CameraStep step) {
    const auto shot = ctx->gpr[3];
    const auto direction = ctx->gpr[6];
    const auto position = ctx->gpr[7];
    const auto rotation = ctx->gpr[8];
    const auto chance = ctx->fpr[1];
    const auto amplitude = ctx->fpr[2];
    const auto steps = band_camera_steps(static_cast<unsigned>(shot), band_animation_word);
    for (unsigned i = 1; i < steps; ++i) {
        step(ctx, true);
        DRAIN_TRAMPOLINE(ctx);
        ctx->gpr[3] = shot;
        ctx->gpr[6] = direction;
        ctx->gpr[7] = position;
        ctx->gpr[8] = rotation;
        ctx->fpr[1] = chance;
        ctx->fpr[2] = amplitude;
    }
    step(ctx, steps != 0);
}
