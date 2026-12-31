#pragma once
#include "rsx_fp_decompiler.h"

typedef struct {
    u64 seed, structural_hash;
    u32 sampled, gamma, expand, valid;
} BandVkFragment;

typedef struct {
    BandVkFragment analysis;
    u32 length;
    u8 bytes[4096];
} BandVkFragmentEntry;

#ifdef __cplusplus
extern "C" {
#endif
extern BandVkFragment *band_vk_fragment_slot(BandVkFragmentEntry cache[64], const u8 *code, u32 size);
#ifdef __cplusplus
}
#endif

// Ask the SDK which instructions can use each operation. The actual
// component masks still come from the active texture registers per draw.
static BandVkFragment *band_vk_analyze_fragment(BandVkFragmentEntry *cache,
                                                const u8 *code, u32 size, BandVkFragment *scratch) {
    BandVkFragment *plan = band_vk_fragment_slot(cache, code, size);
    if (!plan) plan = scratch;
    if (!plan->valid) {
        const u8 enabled[16] = {1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1};
        plan->sampled = rsx_fp_texture_units(code, size);
        plan->gamma = rsx_fp_texture_gamma_units(code, size, enabled);
        plan->expand = rsx_fp_texture_expand_units(code, size, enabled);
        plan->valid = 1;
    }
    return plan;
}

static u64 band_vk_fragment_hash(BandVkFragment *plan, const u8 *code, u32 size, u64 seed) {
    if (!plan->structural_hash || plan->seed != seed) {
        plan->seed = seed;
        plan->structural_hash = rsx_fp_structural_hash(code, size, seed);
    }
    return plan->structural_hash;
}
