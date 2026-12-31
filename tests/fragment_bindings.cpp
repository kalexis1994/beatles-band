// Exercise the real program scanner and key adapter with synthetic RSX code.
#include "rsx_dispatch.h"
#include "rsx_fp_decompiler.h"
#include "rsx_test_programs.h"
#include "vulkan_fragment.h"
#include <cassert>

namespace {
u32 inspected_units;
bool depth_available;

void check_vulkan_fragment_analysis() {
    static BandVkFragmentEntry cache[64]{};
    static_assert(sizeof(BandVkFragmentEntry) == 4136);
    u8 program[32]{};
    assert(!band_vk_fragment_slot(cache, nullptr, 16));
    assert(!band_vk_fragment_slot(cache, program, 15));
    assert(!band_vk_fragment_slot(cache, program, 31));
    assert(!band_vk_fragment_slot(cache, program, 4112));

    // All texture opcodes, including fetches with instruction-level expansion.
    const u32 fetches[] = {0x17, 0x18, 0x19, 0x2f, 0x31, 0x33, 0x34};
    const u32 masks[] = {0xffff, 0, 0x5555, 0xaaaa};
    for (u32 op : fetches) {
        for (u32 unit = 0; unit < 16; ++unit) {
            rsx_test_fp_instr(program, RSX_TEST_FP_OPC(op) | RSX_TEST_FP_TEXU(unit), 0);
            rsx_test_fp_instr(program + 16, RSX_TEST_FP_OPC(op) | RSX_TEST_FP_TEXU(15 - unit)
                              | (1u << 21) | RSX_TEST_FP_END, 0);
            for (u32 mask : masks) {
                BandVkFragment scratch{};
                auto *plan = band_vk_analyze_fragment(cache, program, sizeof program, &scratch);
                assert(plan != &scratch);
                u8 components[16]{};
                for (u32 i = 0; i < 16; ++i)
                    if (mask & (1u << i)) components[i] = 0x8;
                assert(plan->sampled == rsx_fp_texture_units(program, sizeof program));
                assert((plan->sampled & plan->gamma & mask) ==
                       rsx_fp_texture_gamma_units(program, sizeof program, components));
                assert((plan->sampled & plan->expand & mask) ==
                       rsx_fp_texture_expand_units(program, sizeof program, components));
                assert(band_vk_fragment_hash(plan, program, sizeof program, mask) ==
                       rsx_fp_structural_hash(program, sizeof program, mask));
            }
        }
    }
}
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
    check_vulkan_fragment_analysis();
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
