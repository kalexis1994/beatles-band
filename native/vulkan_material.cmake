# The engine and the legacy guest path share the standard pipeline layout.
# Both uniform bindings must agree in both layouts, writes and all pools.
string(REGEX MATCHALL "VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER" uniforms "${vk_code}")
list(LENGTH uniforms uniform_count)
if(NOT uniform_count EQUAL 11)
    message(FATAL_ERROR "Review Vulkan guest uniform bindings before enabling dynamic offsets")
endif()
string(REPLACE "VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER" "VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER_DYNAMIC"
    vk_code "${vk_code}")
band_vk_replace("0, 1, &s_g.set, 0, NULL);" "0, 1, &s_g.set, 2, (const u32[2]){0, 0});")
band_vk_replace("    BandVkDrawState recorded;" [=[    BandVkDrawState recorded;
    BandVkMaterialEntry materials[128];
    unsigned long long material_requests, material_hits;]=])
band_vk_replace("#include \"vulkan_draw_state.h\""
    "#include \"vulkan_draw_state.h\"\n#include \"vulkan_material.h\"")

# The non-batched set keeps its static pixel offset and binds two zeros.
# The ring supplies both offsets at bind time and shares immutable sets.
band_vk_replace("    VkDescriptorSet set = VK_NULL_HANDLE;" [=[    VkDescriptorSet set = VK_NULL_HANDLE;
    u32 uniform_offsets[2] = {0, 0};]=])
band_vk_replace("0, 1, &set, 0, NULL);" "0, 1, &set, 2, uniform_offsets);")
band_vk_replace([=[                VkDescriptorSetLayout lay = P->cube_mask ? s_e2.split_layout : s_g.set_layout;
                VkDescriptorSetAllocateInfo dai = { .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO,
                                                    .descriptorPool = s_eb.pool, .descriptorSetCount = 1,
                                                    .pSetLayouts = &lay };
                if (pvkAllocateDescriptorSets(s_vk.device, &dai, &set) == VK_SUCCESS) {
                    s_eb.sets++;]=] [=[                set = vk_eng_write_descriptors_to(P, VK_NULL_HANDLE, s_eb.ub.buf, 0, 0);
                if (set) {
                    uniform_offsets[0] = (u32)uvs;
                    uniform_offsets[1] = (u32)ups;]=])
band_vk_replace("                    if (!vk_eng_write_descriptors_to(P, set, s_eb.ub.buf, uvs, ups)) return;" "")

band_vk_replace("/* Fill the set the bound pipeline uses:"
    "#include \"vulkan_material_set.h\"\n/* Fill the set the bound pipeline uses:")
band_vk_replace("    if (!set) return VK_NULL_HANDLE;"
    "    const int batched = ubo == s_eb.ub.buf && ubo;\n    if (!batched && !set) return VK_NULL_HANDLE;")
band_vk_replace([=[        const int cube = (P->cube_mask >> u) & 1u;
        VkImageView v = ((s_e2.tex_mask >> u) & 1u) ? vk_eng_sample_view(s_e2.tex[u], cube)
                                                     : VK_NULL_HANDLE;
        VkSampler smp = v ? vk_eng_sampler(&s_e2.samp[u], u) : s_vk.sampler;
        ii[u] = (VkDescriptorImageInfo){ VK_NULL_HANDLE,
                                         v ? v : (cube ? dummy_cube : dummy_2d),
                                         VK_IMAGE_LAYOUT_GENERAL };
        si[u] = (VkDescriptorImageInfo){ smp, VK_NULL_HANDLE, VK_IMAGE_LAYOUT_UNDEFINED };]=] [=[
        ii[u] = (VkDescriptorImageInfo){ VK_NULL_HANDLE, (VkImageView)material.views[u],
                                         VK_IMAGE_LAYOUT_GENERAL };
        si[u] = (VkDescriptorImageInfo){ (VkSampler)material.samplers[u], VK_NULL_HANDLE,
                                         VK_IMAGE_LAYOUT_UNDEFINED };]=])
band_vk_replace([=[        { ubo, ps_off, s_e2.ps_bytes ? s_e2.ps_bytes : 16u },
    };]=] [=[        { ubo, ps_off, s_e2.ps_bytes ? s_e2.ps_bytes : 16u },
    };
    BandVkMaterial material;
    material.buffer = (uint64_t)ubo;
    material.vertex_bytes = (u32)bi[0].range;
    material.pixel_bytes = (u32)bi[1].range;
    material.cube_mask = P->cube_mask;
    material.active_mask = s_e2.tex_mask;
    band_vk_resolve_material(&material, dummy_2d, dummy_cube);
    uint64_t *slot = NULL;
    if (batched) {
        slot = band_vk_material_slot(s_eb.materials, &material, s_eb.flushes);
        band_vk_trace_material(*slot != 0);
        if (*slot) return (VkDescriptorSet)*slot;
        set = band_vk_allocate_material(split);
        if (!set) return VK_NULL_HANDLE;
    }]=])
band_vk_replace("    pvkUpdateDescriptorSets(s_vk.device, n, w, 0, NULL);"
    "    pvkUpdateDescriptorSets(s_vk.device, n, w, 0, NULL);\n    if (slot) *slot = (uint64_t)set;")
