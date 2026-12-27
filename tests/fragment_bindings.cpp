// Exercise the real program scanner and key adapter with synthetic RSX code.
#include "rsx_dispatch.h"
#include "rsx_fp_decompiler.h"
#include "rsx_test_programs.h"
#include <cassert>

namespace {
u32 inspected_units;
bool depth_available;
}

extern "C" {
u64 band_fragment_key(const rsx_dispatch *, const u8 *, u32, u64, u32);
u32 cellGcmResolveLocated(int, u32) { return 0; }
int band_has_depth_view(const rsx_dsp_texture *) { return depth_available; }

void rsx_dsp_get_texture(const rsx_dispatch *, u32 unit, rsx_dsp_texture *out) {
    assert(unit < 16);
    inspected_units |= 1u << unit;
    *out = {};
}
}

void check_fragment_bindings() {
    static rsx_dispatch state{};
    u8 program[32]{};
    auto key = [&](u32 size, u32 expected_units) {
        inspected_units = 0;
        const u32 units = rsx_fp_texture_units(program, size);
        assert(units == expected_units);
        const u64 result = band_fragment_key(&state, program, size, 17, units);
        assert(inspected_units == (units & (1u | (1u << 9))));
        return result;
    };

    rsx_test_fp_tex_r0_tc0(program, 9);
    depth_available = true;
    const u64 depth_key = key(16, 1u << 9);
    depth_available = false;
    assert(depth_key != key(16, 1u << 9));

    // Stale depth and font bindings cannot change an unrelated pipeline.
    rsx_test_fp_tex_r0_tc0(program, 15);
    const u64 color_key = key(16, 1u << 15);
    depth_available = true;
    assert(key(16, 1u << 15) == color_key);
    rsx_test_fp_tex_r0_tc0(program, 0);
    key(16, 1);
    rsx_test_fp_mov_r0_col0(program, RSX_TEST_FP_SWZ_IDENT);
    key(16, 0);
}
