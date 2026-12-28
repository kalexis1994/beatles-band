# Share the enabled device limit with the graphics menu and sampler cache.
band_vk_replace("    VkSampler        sampler;" "    VkSampler        sampler;\n    u32 material_filter;")
band_vk_replace("    want.textureCompressionBC = have.textureCompressionBC;" [=[
    want.textureCompressionBC = have.textureCompressionBC;
    VkPhysicalDeviceProperties properties;
    pvkGetPhysicalDeviceProperties(s_vk.phys, &properties);
    s_vk.material_filter = have.samplerAnisotropy ? (u32)properties.limits.maxSamplerAnisotropy : 0;
    want.samplerAnisotropy = s_vk.material_filter >= 4;]=])

band_vk_replace("static VkSampler vk_eng_sampler(const rsx_be_sampler_desc* d)"
    "#include \"vulkan_sampling.h\"\nstatic VkSampler vk_eng_sampler(const rsx_be_sampler_desc* d, u32 unit)")
band_vk_replace("vk_eng_sampler(&s_e2.samp[u])" "vk_eng_sampler(&s_e2.samp[u], u)")
band_vk_replace([=[    u32 lo, hi;
    memcpy(&lo, &d->min_lod, 4); memcpy(&hi, &d->max_lod, 4);
    const u64 key = (u64)d->min_linear | ((u64)d->mag_linear << 1) | ((u64)d->mip_linear << 2)
                  | ((u64)d->mip_present << 3) | ((u64)(d->wrap_s & 0xF) << 4)
                  | ((u64)(d->wrap_t & 0xF) << 8) | ((u64)(d->wrap_r & 0xF) << 12)
                  | ((u64)(lo >> 16) << 16) | ((u64)(hi >> 16) << 32);]=] [=[
    u64 key = band_vulkan_sampler_key(*d);
    if (s_vk.material_filter >= 4 && d->mip_present && d->min_linear && d->mag_linear)
        key = band_vulkan_material_key(key, unit);]=])
band_vk_replace("#define VK_ENG_SAMP_CACHE 64" "#define VK_ENG_SAMP_CACHE 256")
band_vk_replace("    VkSampler smp;\n    if (pvkCreateSampler(s_vk.device, &sci, NULL, &smp) != VK_SUCCESS) return s_vk.sampler;"
    [=[    band_vk_configure_sampling(&sci, d, key);
    VkSampler smp;
    if (pvkCreateSampler(s_vk.device, &sci, NULL, &smp) != VK_SUCCESS) return s_vk.sampler;]=])
