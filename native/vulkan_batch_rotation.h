#pragma once

// Cursors are relative to the owned range. All SDK buffer offsets are
// absolute, including offsets used by descriptors and host writes.
static VkDeviceSize band_vk_reserve_range(VkDeviceSize *head, VkDeviceSize capacity,
                                          VkDeviceSize bytes, VkDeviceSize alignment) {
    const VkDeviceSize size = s_vk.spare_cmd ? capacity / 2 : capacity;
    const VkDeviceSize base = s_vk.upper_range ? size : 0;
    if (!alignment || *head > size || bytes > size - *head) return (VkDeviceSize)-1;
    const VkDeviceSize remainder = (base + *head) % alignment;
    const VkDeviceSize padding = remainder ? alignment - remainder : 0;
    if (padding > size - *head - bytes) return (VkDeviceSize)-1;
    const VkDeviceSize offset = *head + padding;
    *head = offset + bytes;
    return base + offset;
}

// Called after submission. The newly submitted slot stays untouched while
// the CPU acquires the older slot. Publish the swap only after both checks.
static int band_vk_rotate_batch(void) {
    if (band_vk_wait_spare()) return -1;
    if (pvkResetDescriptorPool(s_vk.device, s_vk.spare_descriptors, 0) != VK_SUCCESS) {
        VK_LOG("cannot reset the retired graphics descriptor pool\n");
        return -1;
    }
    band_vk_collect_targets(s_vk.upper_range ^ 1u);
    const VkCommandBuffer submitted = s_vk.cmd;
    const VkFence signal = s_vk.fence;
    const VkDescriptorPool descriptors = s_eb.pool;
    s_vk.cmd = s_vk.spare_cmd;
    s_vk.fence = s_vk.spare_fence;
    s_eb.pool = s_vk.spare_descriptors;
    s_vk.spare_cmd = submitted;
    s_vk.spare_fence = signal;
    s_vk.spare_descriptors = descriptors;
    s_vk.spare_busy = 1;
    s_vk.batch_in_flight = 0;
    s_vk.upper_range ^= 1;
    s_vk.present_order = 1;
    s_eb_pending = 0;
    s_eb.vb_head = s_eb.ib_head = s_eb.ub_head = s_eb.sb_head = 0;
    s_eb.sets = 0;
    ++s_eb.flushes;
    return 0;
}
