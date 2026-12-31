#pragma once

_Static_assert(RSX_MAX_TEXTURES == 16 && RSX_SPIRV_VPCONST_BINDING == 0 &&
               RSX_SPIRV_PSCONST_BINDING == 1 && VK_EB_UB_BYTES <= UINT32_MAX,
               "Review the material bindings and dynamic offset order");

// Resolve handles before looking up descriptors. The engine can recycle a
// texture index or change anisotropy without changing the guest draw ID.
static void band_vk_resolve_material(BandVkMaterial *material, VkImageView dummy_2d,
                                     VkImageView dummy_cube) {
    for (u32 u = 0; u < RSX_MAX_TEXTURES; ++u) {
        const int cube = (material->cube_mask >> u) & 1u;
        VkImageView view = (material->active_mask & (1u << u))
            ? vk_eng_sample_view(s_e2.tex[u], cube) : VK_NULL_HANDLE;
        const VkSampler sampler = view ? vk_eng_sampler(&s_e2.samp[u], u) : s_vk.sampler;
        material->views[u] = (uint64_t)(view ? view : (cube ? dummy_cube : dummy_2d));
        material->samplers[u] = (uint64_t)sampler;
    }
}

static VkDescriptorSet band_vk_allocate_material(int split) {
    VkDescriptorSetLayout layout = split ? s_e2.split_layout : s_g.set_layout;
    const VkDescriptorSetAllocateInfo info = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO,
        .descriptorPool = s_eb.pool, .descriptorSetCount = 1, .pSetLayouts = &layout
    };
    VkDescriptorSet set;
    if (pvkAllocateDescriptorSets(s_vk.device, &info, &set) != VK_SUCCESS) return VK_NULL_HANDLE;
    ++s_eb.sets;
    return set;
}

static void band_vk_trace_material(int reused) {
    if (!s_vk.trace_batches) return;
    s_eb.material_hits += reused;
    if (++s_eb.material_requests % 4096 == 0)
        VK_LOG("material descriptors: %llu reused of %llu requests\n",
               s_eb.material_hits, s_eb.material_requests);
}
