#pragma once
#include <stdbool.h>
#include "selector_panel.h"
#include "selector_spirv.h"

typedef struct BandPanelRegion {
    PanelBounds bounds;
    float opacity;
    u32 first_pixel;
} BandPanelRegion;
_Static_assert(sizeof(BandPanelRegion) == 24, "Check selector shader push constants");

// The panel worker caps the compact raster at 200% of 344 x 146 at 1080p.
#define BAND_COMPACT_BYTES (688u * 292u * 4u)
typedef struct BandPerformanceDisplay {
    uint64_t video_bytes;
    uint32_t width, height, pipelines, hdr, vsync, reserved;
} BandPerformanceDisplay;
_Static_assert(sizeof(BandPerformanceDisplay) == 32, "Check performance panel ABI");
extern void band_vulkan_settings(u32 max_anisotropy);
extern bool band_performance_active(void);
extern PanelBounds band_performance_pixels(BandPerformanceDisplay, uint8_t *, uint32_t);

static void band_vk_panel_destroy(void) {
    VkDevice device = s_vk.device;
    if (s_vk.panel.pipeline) pvkDestroyPipeline(device, s_vk.panel.pipeline, NULL);
    if (s_vk.panel.layout) pvkDestroyPipelineLayout(device, s_vk.panel.layout, NULL);
    if (s_vk.panel.pool) pvkDestroyDescriptorPool(device, s_vk.panel.pool, NULL);
    if (s_vk.panel.bindings) pvkDestroyDescriptorSetLayout(device, s_vk.panel.bindings, NULL);
    for (u32 i = 0; i < VK_PRESENT_SLOTS; ++i) vk_destroy_buffer(&s_vk.panel.pixels[i]);
    memset(&s_vk.panel, 0, sizeof s_vk.panel);
}

static int band_vk_panel_slot(u32 slot, u32 bytes) {
    vk_buffer *buffer = &s_vk.panel.pixels[slot];
    if (vk_create_host_buffer(buffer, bytes, VK_BUFFER_USAGE_STORAGE_BUFFER_BIT) ||
        !buffer->coherent || !buffer->ptr) return -1;
    VkDescriptorSetAllocateInfo alloc = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO,
        .descriptorPool = s_vk.panel.pool, .descriptorSetCount = 1,
        .pSetLayouts = &s_vk.panel.bindings
    };
    VkDescriptorSet *set = &s_vk.panel.sets[slot];
    if (pvkAllocateDescriptorSets(s_vk.device, &alloc, set) != VK_SUCCESS) return -1;
    VkDescriptorImageInfo image = { .imageView = s_vk.color.view, .imageLayout = VK_IMAGE_LAYOUT_GENERAL };
    VkDescriptorBufferInfo pixels = { .buffer = buffer->buf, .range = bytes };
    VkWriteDescriptorSet writes[] = {
        { .sType = VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET, .dstSet = *set, .dstBinding = 0,
          .descriptorCount = 1, .descriptorType = VK_DESCRIPTOR_TYPE_STORAGE_IMAGE, .pImageInfo = &image },
        { .sType = VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET, .dstSet = *set, .dstBinding = 1,
          .descriptorCount = 1, .descriptorType = VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, .pBufferInfo = &pixels }
    };
    pvkUpdateDescriptorSets(s_vk.device, 2, writes, 0, NULL);
    return 0;
}

static int band_vk_panel_create(void) {
    const PanelBounds b = band_selector_bounds();
    if (!b.width || !b.height || b.width > s_vk.width || b.height > s_vk.height ||
        b.left > s_vk.width - b.width || b.top > s_vk.height - b.height ||
        b.width > (UINT32_MAX - BAND_COMPACT_BYTES) / 4 / b.height) return -1;

    VkDescriptorSetLayoutBinding bindings[] = {
        { 0, VK_DESCRIPTOR_TYPE_STORAGE_IMAGE, 1, VK_SHADER_STAGE_COMPUTE_BIT, NULL },
        { 1, VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, 1, VK_SHADER_STAGE_COMPUTE_BIT, NULL }
    };
    VkDescriptorSetLayoutCreateInfo descriptors = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO,
        .bindingCount = 2, .pBindings = bindings
    };
    if (pvkCreateDescriptorSetLayout(s_vk.device, &descriptors, NULL, &s_vk.panel.bindings) != VK_SUCCESS)
        return -1;
    VkDescriptorPoolSize sizes[] = {
        { VK_DESCRIPTOR_TYPE_STORAGE_IMAGE, VK_PRESENT_SLOTS },
        { VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, VK_PRESENT_SLOTS }
    };
    VkDescriptorPoolCreateInfo pool = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO,
        .maxSets = VK_PRESENT_SLOTS, .poolSizeCount = 2, .pPoolSizes = sizes
    };
    if (pvkCreateDescriptorPool(s_vk.device, &pool, NULL, &s_vk.panel.pool) != VK_SUCCESS) return -1;
    for (u32 i = 0; i < VK_PRESENT_SLOTS; ++i)
        if (band_vk_panel_slot(i, b.width * b.height * 4 + BAND_COMPACT_BYTES)) return -1;

    VkPushConstantRange range = { VK_SHADER_STAGE_COMPUTE_BIT, 0, sizeof(BandPanelRegion) };
    VkPipelineLayoutCreateInfo layout = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO,
        .setLayoutCount = 1, .pSetLayouts = &s_vk.panel.bindings,
        .pushConstantRangeCount = 1, .pPushConstantRanges = &range
    };
    if (pvkCreatePipelineLayout(s_vk.device, &layout, NULL, &s_vk.panel.layout) != VK_SUCCESS) return -1;
    VkShaderModule module;
    if (vk_create_shader(band_selector_spirv, sizeof band_selector_spirv, &module)) return -1;
    VkComputePipelineCreateInfo shader = {
        .sType = VK_STRUCTURE_TYPE_COMPUTE_PIPELINE_CREATE_INFO,
        .layout = s_vk.panel.layout,
        .stage = { .sType = VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO,
                   .module = module, .stage = VK_SHADER_STAGE_COMPUTE_BIT, .pName = "main" }
    };
    const VkResult result = pvkCreateComputePipelines(s_vk.device, VK_NULL_HANDLE, 1, &shader,
                                                     NULL, &s_vk.panel.pipeline);
    pvkDestroyShaderModule(s_vk.device, module, NULL);
    return result != VK_SUCCESS;
}

static int band_vk_panel_init(void) {
    if (!band_vk_panel_create()) return 0;
    VK_LOG("Could not initialize the control panel shader\n");
    band_vk_panel_destroy();
    return -1;
}

static void band_vk_blend_region(VkCommandBuffer cmd, u32 slot, BandPanelRegion region) {
    const PanelBounds b = region.bounds;
    if (!(region.opacity > 0) || !b.width || !b.height) return;
    vk_barrier_image_on(cmd, s_vk.color.img, VK_IMAGE_ASPECT_COLOR_BIT, VK_IMAGE_LAYOUT_GENERAL);
    pvkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_COMPUTE, s_vk.panel.pipeline);
    pvkCmdBindDescriptorSets(cmd, VK_PIPELINE_BIND_POINT_COMPUTE, s_vk.panel.layout,
                             0, 1, &s_vk.panel.sets[slot], 0, NULL);
    pvkCmdPushConstants(cmd, s_vk.panel.layout, VK_SHADER_STAGE_COMPUTE_BIT, 0, sizeof region, &region);
    pvkCmdDispatch(cmd, (b.width + 15) / 16, (b.height + 15) / 16, 1);
    vk_barrier_image_on(cmd, s_vk.color.img, VK_IMAGE_ASPECT_COLOR_BIT, VK_IMAGE_LAYOUT_GENERAL);
}

static void band_vk_panel_draw(VkCommandBuffer cmd, u32 slot) {
    band_vulkan_settings(s_vk.material_filter);
    const PanelBounds b = band_selector_bounds();
    uint8_t *pixels = s_vk.panel.pixels[slot].ptr;
    const u32 bytes = b.width * b.height * 4;
    const float opacity = band_selector_rgba(pixels, bytes, b.width, b.height);
    band_vk_blend_region(cmd, slot, (BandPanelRegion){ b, opacity, 0 });
    if (!band_performance_active()) return;
    const BandPerformanceDisplay frame = { .width = s_vk.width, .height = s_vk.height, .vsync = 1 };
    const PanelBounds panel = band_performance_pixels(frame, pixels + bytes, BAND_COMPACT_BYTES);
    band_vk_blend_region(cmd, slot, (BandPanelRegion){ panel, 1.f, bytes / 4 });
}
