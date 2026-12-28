#pragma once

// Included after the SDK's sampler helpers. Only opaque, depth-writing
// 2D materials can use the enhanced descriptor. Keep the original key
// for all other draws, including transparent sprites and post-processing.
typedef struct BandMaterialSampler {
    u32 format, filter, levels, control, depth_test, depth_write, blend;
} BandMaterialSampler;
_Static_assert(sizeof(BandMaterialSampler) == 28, "Material sampler ABI mismatch");
extern u64 band_material_sampler_key(u64 key, BandMaterialSampler state, u32 quality);

// Both backends reserve bits 48..63 for the Rust sampling policy.
enum { BAND_SAMPLER_ANISOTROPY_SHIFT = 48 };

static u64 band_filter_key(u64 key, const rsx_dsp_texture *texture, u32 quality) {
    if (texture->dimension != 2 || texture->cubemap || texture->mipmaps <= 1)
        return key;
    const BandMaterialSampler material = {
        texture->format, texture->filter, texture->mipmaps, texture->control0,
        rsx_dsp_reg(&g.rsx, M_DEPTH_TEST_ENABLE), rsx_dsp_reg(&g.rsx, M_DEPTH_WRITE),
        rsx_dsp_reg(&g.rsx, M_BLEND_ENABLE)
    };
    return band_material_sampler_key(key, material, quality);
}
