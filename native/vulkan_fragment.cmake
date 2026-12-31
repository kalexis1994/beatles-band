# Keep the analysis with the engine that owns the current program.
band_engine_site("#include \"rsx_fp_decompiler.h\"" [=[#include "rsx_fp_decompiler.h"
#include "vulkan_fragment.h"
_Static_assert(sizeof(BandVkFragmentEntry) == 4136 && RSX_DSP_NUM_TEXTURES == 16,
               "Review Rust fragment analysis ABI");]=])
band_engine_site("    eng_vp_memo vp_memo[ENG_VP_MEMO];" [=[    eng_vp_memo vp_memo[ENG_VP_MEMO];
    BandVkFragmentEntry fragments[64];]=])
band_engine_site("    u32 shadow_mask = 0;" [=[    u32 shadow_mask = 0;
    u8 gamma_masks[RSX_DSP_NUM_TEXTURES] = {0}, expand_masks[RSX_DSP_NUM_TEXTURES] = {0};
    u32 gamma_units = 0, expand_units = 0;]=])

# Fold both color operations into the existing sampled texture traversal.
band_engine_site([=[
        if (shadow[u].enabled) shadow_mask |= 1u << u;
    }
    u8 gamma_masks[RSX_DSP_NUM_TEXTURES] = {0};
    if (!fixed) for (u32 u = 0; u < RSX_DSP_NUM_TEXTURES; ++u) {
        rsx_dsp_texture t; eng_get_texture(u, &t);
        if (t.enabled) gamma_masks[u] = rsx_texture_gamma_mask(t.format, t.remap, t.filter, t.wrap);
    }
    const u32 gamma_units = fixed ? 0 : rsx_fp_texture_gamma_units(fp_uc, fp_size, gamma_masks);
    for (u32 u = 0; u < RSX_DSP_NUM_TEXTURES; ++u)
        if (!(gamma_units & (1u << u))) gamma_masks[u] = 0;
    /* Texture sign expansion: SET_TEXTURE_ADDRESS's UNSIGNED_REMAP_BIASED
     * asks that every fetch come back re-centred to -1..1. Same rule as
     * gamma: only units the program samples count. */
    u8 expand_masks[RSX_DSP_NUM_TEXTURES] = {0};
    if (!fixed) for (u32 u = 0; u < RSX_DSP_NUM_TEXTURES; ++u) {
        rsx_dsp_texture t; eng_get_texture(u, &t);
        if (t.enabled) expand_masks[u] = rsx_texture_expand_mask(t.format, t.remap, t.filter, t.wrap);
    }
    const u32 expand_units = fixed ? 0 : rsx_fp_texture_expand_units(fp_uc, fp_size, expand_masks);
    for (u32 u = 0; u < RSX_DSP_NUM_TEXTURES; ++u)
        if (!(expand_units & (1u << u))) expand_masks[u] = 0;
]=] [=[        const u32 bit = 1u << u;
        if (shadow[u].enabled) shadow_mask |= bit;
        if (t.enabled && (fragment->gamma & bit)) {
            gamma_masks[u] = rsx_texture_gamma_mask(t.format, t.remap, t.filter, t.wrap);
            if (gamma_masks[u]) gamma_units |= bit;
        }
        if (t.enabled && (fragment->expand & bit)) {
            expand_masks[u] = rsx_texture_expand_mask(t.format, t.remap, t.filter, t.wrap);
            if (expand_masks[u]) expand_units |= bit;
        }
    }
]=])
