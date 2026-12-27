#pragma once

_Static_assert(sizeof(rsx_be_sampler_desc) == 16, "Sampler ABI mismatch");
_Static_assert(offsetof(rsx_be_sampler_desc, min_lod) == 8, "Sampler LOD offset mismatch");
extern u64 band_vulkan_sampler_key(rsx_be_sampler_desc sampler);
extern u64 band_vulkan_material_key(u64 key, u32 unit);

static void band_vk_configure_sampling(VkSamplerCreateInfo *info,
                                       const rsx_be_sampler_desc *sampler, u64 key) {
    const u32 level = (u32)(key >> 48);
    if (level > 1) {
        info->anisotropyEnable = VK_TRUE;
        info->maxAnisotropy = (float)level;
    }
    // Match the engine's decoded border class. Arbitrary guest colors
    // use the edge texel on devices without a custom border extension.
    if (sampler->border == 1) info->borderColor = VK_BORDER_COLOR_FLOAT_OPAQUE_BLACK;
    if (sampler->border == 2) info->borderColor = VK_BORDER_COLOR_FLOAT_OPAQUE_WHITE;
    if (sampler->border == 3) {
        if (sampler->wrap_s == 4) info->addressModeU = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE;
        if (sampler->wrap_t == 4) info->addressModeV = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE;
        if (sampler->wrap_r == 4) info->addressModeW = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE;
    }
}
