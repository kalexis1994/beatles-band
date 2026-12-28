#pragma once

// A new texture has no earlier readers. Its first upload already orders
// transfers after preceding commands, including this whole-image transition.
// Keep it in the same batch until a consumer requires CPU-visible results.
static int band_vk_initialize_texture(VkImage image) {
    if (band_vk_retire_submitted()) return -1;
    const int batched = vk_eb_active();
    if (batched) band_vk_end_pass();
    if ((!batched || !s_eb_pending) && vk_begin()) return -1;
    vk_barrier_image(image, VK_IMAGE_ASPECT_COLOR_BIT, VK_IMAGE_LAYOUT_UNDEFINED);
    if (!batched) return vk_submit_and_wait();
    if (++s_eb_pending >= vk_eb_max()) return vk_eng_flush();
    return 0;
}
