#pragma once
#include "material_filter.h"

static u64 band_sampler_key(const rsx_dsp_texture *texture) {
    return band_filter_key(sampler_key(texture), texture);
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
