#pragma once

// Included after the SDK's sampler helpers. Only opaque, depth-writing
// 2D materials can use the enhanced descriptor. Keep the original key
// for all other draws, including transparent sprites and post-processing.
typedef struct BandMaterialSampler {
    u32 format, filter, levels, control, depth_test, depth_write, blend;
} BandMaterialSampler;
_Static_assert(sizeof(BandMaterialSampler) == 28, "Material sampler ABI mismatch");
extern u64 band_material_sampler_key(u64 key, BandMaterialSampler state);

// Live Draw stores filter, wrapping and LOD in bits 0..41.
enum { BAND_SAMPLER_ANISOTROPY_SHIFT = 48 };

static u64 band_sampler_key(const rsx_dsp_texture *texture) {
    const u64 key = sampler_key(texture);
    if (texture->dimension != 2 || texture->cubemap || texture->mipmaps <= 1)
        return key;
    const BandMaterialSampler material = {
        texture->format, texture->filter, texture->mipmaps, texture->control0,
        rsx_dsp_reg(&g.rsx, M_DEPTH_TEST_ENABLE), rsx_dsp_reg(&g.rsx, M_DEPTH_WRITE),
        rsx_dsp_reg(&g.rsx, M_BLEND_ENABLE)
    };
    return band_material_sampler_key(key, material);
}

static D3D12_SAMPLER_DESC band_sampler_descriptor(const rsx_dsp_texture *texture, u64 key) {
    D3D12_SAMPLER_DESC descriptor = decode_sampler(texture);
    const u32 level = (u32)(key >> BAND_SAMPLER_ANISOTROPY_SHIFT);
    if (level > 1) {
        descriptor.Filter = D3D12_FILTER_ANISOTROPIC;
        descriptor.MaxAnisotropy = level;
    }
    return descriptor;
}
