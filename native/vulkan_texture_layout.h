#pragma once

// Fresh attachments and textures have no earlier readers. Keep their
// transitions and optional clears in the recording that first uses them.
static int band_vk_begin_image(VkImage image, VkImageAspectFlags aspect) {
    if (band_vk_retire_submitted()) return -1;
    const int batched = vk_eb_active();
    if (batched) band_vk_end_pass();
    if ((!batched || !s_eb_pending) && vk_begin()) return -1;
    vk_barrier_image(image, aspect, VK_IMAGE_LAYOUT_UNDEFINED);
    return 0;
}

static int band_vk_finish_image(void) {
    if (!vk_eb_active()) return vk_submit_and_wait();
    if (++s_eb_pending >= vk_eb_max()) return vk_eng_flush();
    return 0;
}

static int band_vk_initialize_texture(VkImage image) {
    if (band_vk_begin_image(image, VK_IMAGE_ASPECT_COLOR_BIT)) return -1;
    return band_vk_finish_image();
}
