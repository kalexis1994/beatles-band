#pragma once
#include "color_copy.h"

// Use the draw queue so both a preceding render pass and the next consumer
// are ordered without a staging allocation or a CPU fence per rectangle.
int band_vk_copy_color(u32 source, u32 destination, BandColorCopy copy) {
    const vk_eng_obj *src = vk_eng_get(source, VK_ENG_COLOR);
    const vk_eng_obj *dst = vk_eng_get(destination, VK_ENG_COLOR);
    if (!src || !dst || src->im.img == dst->im.img || src->fmt != dst->fmt ||
        src->bpp != 4 || src->w != copy.width || src->h != copy.height ||
        dst->w != copy.width || dst->h != copy.height || !vk_eb_active()) return 0;

    band_vk_end_pass();
    if (!s_eb_pending && vk_begin()) return 0;
    const VkOffset3D origin = {
        (int32_t)((copy.offset_bytes % copy.pitch_bytes) / 4),
        (int32_t)(copy.offset_bytes / copy.pitch_bytes), 0
    };
    const VkImageCopy region = {
        .srcSubresource = { VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1 },
        .dstSubresource = { VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1 },
        .srcOffset = origin, .dstOffset = origin,
        .extent = { copy.output_size & 0xffffu, copy.output_size >> 16, 1 }
    };
    vk_barrier_image(src->im.img, VK_IMAGE_ASPECT_COLOR_BIT, VK_IMAGE_LAYOUT_GENERAL);
    vk_barrier_image(dst->im.img, VK_IMAGE_ASPECT_COLOR_BIT, VK_IMAGE_LAYOUT_GENERAL);
    pvkCmdCopyImage(s_vk.cmd, src->im.img, VK_IMAGE_LAYOUT_GENERAL,
                    dst->im.img, VK_IMAGE_LAYOUT_GENERAL, 1, &region);
    vk_barrier_image(dst->im.img, VK_IMAGE_ASPECT_COLOR_BIT, VK_IMAGE_LAYOUT_GENERAL);
    if (destination == s_vk.tile_surface) s_vk.tile_serial = 0;
    vk_eb_recorded();
    return 1;
}
