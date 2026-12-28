#pragma once
#include "vulkan_batch_rotation.h"

static void band_vk_close_spare(void) {
    // vk_eb_release drained both graphics slots. A target retired between
    // batches at shutdown may never have received a post-present submission.
    if (s_vk.retired[0].image_count || s_vk.retired[1].image_count)
        vk_present_wait_gpu();
    band_vk_collect_targets(0);
    band_vk_collect_targets(1);
    if (s_vk.spare_cmd)
        pvkFreeCommandBuffers(s_vk.device, s_vk.pool, 1, &s_vk.spare_cmd);
    if (s_vk.spare_fence)
        pvkDestroyFence(s_vk.device, s_vk.spare_fence, NULL);
    if (s_vk.spare_descriptors)
        pvkDestroyDescriptorPool(s_vk.device, s_vk.spare_descriptors, NULL);
    s_vk.spare_cmd = VK_NULL_HANDLE;
    s_vk.spare_fence = VK_NULL_HANDLE;
    s_vk.spare_descriptors = VK_NULL_HANDLE;
    s_vk.upper_range = s_vk.spare_busy = 0;
}

// Allocate only metadata. Both slots share the original host-coherent
// buffers, with disjoint ranges for vertices, indices, uniforms and uploads.
static void band_vk_open_spare(const VkDescriptorPoolCreateInfo *descriptors) {
    s_vk.trace_batches = vk_env_on("BAND_VK_BATCH_TRACE");
    if (!vk_present_direct_wanted() || vk_env_on("BAND_VK_SINGLE_BATCH")) return;
    const VkCommandBufferAllocateInfo commands = {
        .sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO,
        .commandPool = s_vk.pool, .level = VK_COMMAND_BUFFER_LEVEL_PRIMARY,
        .commandBufferCount = 1
    };
    const VkFenceCreateInfo fence = { .sType = VK_STRUCTURE_TYPE_FENCE_CREATE_INFO };
    VkDescriptorPool pool;
    VkFence signal;
    VkCommandBuffer command;
    if (pvkCreateDescriptorPool(s_vk.device, descriptors, NULL, &pool) != VK_SUCCESS)
        goto fail;
    s_vk.spare_descriptors = pool;
    if (pvkCreateFence(s_vk.device, &fence, NULL, &signal) != VK_SUCCESS) goto fail;
    s_vk.spare_fence = signal;
    if (pvkAllocateCommandBuffers(s_vk.device, &commands, &command) != VK_SUCCESS) goto fail;
    s_vk.spare_cmd = command;
    VK_LOG("direct presentation with two graphics command buffers\n");
    return;
fail:
    band_vk_close_spare();
    VK_LOG("second graphics slot unavailable, retaining single-buffer submission\n");
}
