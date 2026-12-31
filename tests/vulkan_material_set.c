// Exercise the SDK boundary without a Vulkan device or guest assets.
#include <assert.h>
#include <stddef.h>
#include <stdint.h>
#include "vulkan_material.h"

typedef uint32_t u32;
typedef uint64_t VkImageView, VkSampler, VkDescriptorSetLayout, VkDescriptorSet;
enum {
    RSX_MAX_TEXTURES = 16, RSX_SPIRV_VPCONST_BINDING = 0,
    RSX_SPIRV_PSCONST_BINDING = 1, VK_EB_UB_BYTES = 32 << 20,
    VK_NULL_HANDLE = 0, VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO = 1, VK_SUCCESS = 0
};
#define VK_LOG(...) ((void)0)
typedef struct {
    u32 sType, descriptorPool, descriptorSetCount;
    const VkDescriptorSetLayout *pSetLayouts;
} VkDescriptorSetAllocateInfo;
static struct { u32 tex[16], samp[16], split_layout; } s_e2;
static struct { u32 set_layout; } s_g;
static struct { u32 device, sampler, trace_batches; } s_vk;
static struct { u32 pool, sets, material_requests, material_hits; } s_eb;
static u32 generation;
static VkImageView vk_eng_sample_view(u32 id, int cube) {
    return id == 2 && cube ? 100 + generation : 0;
}
static VkSampler vk_eng_sampler(const u32 *sampler, u32 unit) {
    assert(unit == 15);
    return *sampler;
}
static int pvkAllocateDescriptorSets(u32 device, const VkDescriptorSetAllocateInfo *info,
                                     VkDescriptorSet *set) {
    assert(device == 3 && info->descriptorPool == 9 && info->descriptorSetCount == 1);
    if (!*info->pSetLayouts) return -1;
    *set = *info->pSetLayouts + 100;
    return VK_SUCCESS;
}

#include "vulkan_material_set.h"

int main(void) {
    BandVkMaterial material = {.active_mask = 0x8001, .cube_mask = 0x8002};
    s_vk.sampler = 8;
    s_e2.tex[15] = 2;
    s_e2.samp[15] = 5;
    band_vk_resolve_material(&material, 10, 11);
    assert(material.views[0] == 10 && material.views[1] == 11);
    assert(material.samplers[0] == 8 && material.samplers[1] == 8);
    assert(material.views[15] == 100 && material.samplers[15] == 5);
    ++generation;
    s_e2.samp[15] = 6;
    band_vk_resolve_material(&material, 10, 11);
    assert(material.views[15] == 101 && material.samplers[15] == 6);
    material.active_mask = 0;
    band_vk_resolve_material(&material, 10, 11);
    assert(material.views[15] == 11 && material.samplers[15] == 8);

    s_vk.device = 3;
    s_eb.pool = 9;
    assert(!band_vk_allocate_material(1) && !s_eb.sets);
    s_g.set_layout = 1;
    s_e2.split_layout = 2;
    assert(band_vk_allocate_material(0) == 101);
    assert(band_vk_allocate_material(1) == 102 && s_eb.sets == 2);
    band_vk_trace_material(1);
    assert(!s_eb.material_requests);
    s_vk.trace_batches = 1;
    band_vk_trace_material(1);
    band_vk_trace_material(0);
    assert(s_eb.material_requests == 2 && s_eb.material_hits == 1);
    return 0;
}
