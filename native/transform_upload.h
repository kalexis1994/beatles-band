#pragma once
#include "rsx_dispatch.h"

_Static_assert(RSX_DSP_NUM_REGS == 16384 && RSX_DSP_VP_WORDS == 544 * 4 &&
               RSX_DSP_NUM_CONSTANTS == 512, "Review Rust transform upload dimensions");
extern _Bool band_upload_transform(u32 method, const u8 *source, u32 count,
                                   u32 *registers, u32 *writes, u32 *program, u32 (*constants)[4]);

static int band_dispatch_transform(rsx_dispatch *state, u32 method, const u8 *source, u32 count) {
    return band_upload_transform(method, source, count, state->regs, state->seen,
                                 state->vp, state->constants);
}
