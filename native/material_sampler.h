#pragma once
#include "material_filter.h"

_Static_assert(RSX_TEX_FMT_DXT1 == 0x86 && RSX_TEX_FMT_DXT23 == 0x87 &&
               RSX_TEX_FMT_DXT45 == 0x88 && RSX_TEX_FMT_LINEAR == 0x20 &&
               RSX_TEX_FMT_UNNORM == 0x40, "Review the Rust texture source policy");
extern _Bool band_requires_texture_memory(u32 format);

static u64 band_sampler_key(const rsx_dsp_texture *texture) {
    return band_filter_key(sampler_key(texture), texture, g.material_anisotropy);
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
