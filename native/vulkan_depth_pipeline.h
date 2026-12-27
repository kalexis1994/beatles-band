#pragma once
#include "packed_depth_spirv.h"

static void band_vk_depth_destroy(void) {
    if (s_vk.depth_pipeline) pvkDestroyPipeline(s_vk.device, s_vk.depth_pipeline, NULL);
    if (s_vk.depth_layout) pvkDestroyPipelineLayout(s_vk.device, s_vk.depth_layout, NULL);
    if (s_vk.depth_bindings) pvkDestroyDescriptorSetLayout(s_vk.device, s_vk.depth_bindings, NULL);
    s_vk.depth_pipeline = VK_NULL_HANDLE;
    s_vk.depth_layout = VK_NULL_HANDLE;
    s_vk.depth_bindings = VK_NULL_HANDLE;
}

static int band_vk_depth_pipeline(void) {
    if (s_vk.depth_pipeline) return 1;
    const VkDescriptorSetLayoutBinding bindings[] = {
        { 0, VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE, 1, VK_SHADER_STAGE_COMPUTE_BIT, NULL },
        { 1, VK_DESCRIPTOR_TYPE_STORAGE_IMAGE, 1, VK_SHADER_STAGE_COMPUTE_BIT, NULL }
    };
    const VkDescriptorSetLayoutCreateInfo descriptors = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO,
        .bindingCount = 2, .pBindings = bindings
    };
    const VkPipelineLayoutCreateInfo layout = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO,
        .setLayoutCount = 1, .pSetLayouts = &s_vk.depth_bindings
    };
    VkShaderModule module;
    if (pvkCreateDescriptorSetLayout(s_vk.device, &descriptors, NULL, &s_vk.depth_bindings) != VK_SUCCESS ||
        pvkCreatePipelineLayout(s_vk.device, &layout, NULL, &s_vk.depth_layout) != VK_SUCCESS ||
        vk_create_shader(band_depth_spirv, sizeof band_depth_spirv, &module)) {
        band_vk_depth_destroy();
        return 0;
    }
    const VkComputePipelineCreateInfo pipeline = {
        .sType = VK_STRUCTURE_TYPE_COMPUTE_PIPELINE_CREATE_INFO,
        .layout = s_vk.depth_layout,
        .stage = { .sType = VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO,
                   .module = module, .stage = VK_SHADER_STAGE_COMPUTE_BIT, .pName = "main" }
    };
    const VkResult result = pvkCreateComputePipelines(s_vk.device, VK_NULL_HANDLE, 1, &pipeline,
                                                      NULL, &s_vk.depth_pipeline);
    pvkDestroyShaderModule(s_vk.device, module, NULL);
    if (result != VK_SUCCESS) band_vk_depth_destroy();
    return result == VK_SUCCESS;
}

static int band_vk_create_depth(vk_eng_obj *target, u32 w, u32 h) {
    const VkImageUsageFlags base = VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT |
        VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT;
    const VkImageUsageFlags sampled = base | VK_IMAGE_USAGE_SAMPLED_BIT;
    VkImageFormatProperties limits;
    const VkFormat format = s_vk.depth_format;
    if ((format == VK_FORMAT_D32_SFLOAT || format == VK_FORMAT_D32_SFLOAT_S8_UINT) &&
        pvkGetPhysicalDeviceImageFormatProperties(s_vk.phys, format, VK_IMAGE_TYPE_2D,
            VK_IMAGE_TILING_OPTIMAL, sampled, 0, &limits) == VK_SUCCESS &&
        w <= limits.maxExtent.width && h <= limits.maxExtent.height) {
        if (!vk_create_image(&target->im, format, w, h, sampled, s_vk.depth_aspect)) {
            const VkImageViewCreateInfo view = {
                .sType = VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO,
                .image = target->im.img, .format = format, .viewType = VK_IMAGE_VIEW_TYPE_2D,
                .subresourceRange = { VK_IMAGE_ASPECT_DEPTH_BIT, 0, 1, 0, 1 }
            };
            if (pvkCreateImageView(s_vk.device, &view, NULL, &target->depth_view) != VK_SUCCESS)
                target->depth_view = VK_NULL_HANDLE;
            return 0;
        }
        vk_destroy_image(&target->im);
    }
    return vk_create_image(&target->im, format, w, h, base, s_vk.depth_aspect);
}
