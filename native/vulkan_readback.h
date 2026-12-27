#pragma once

typedef struct BandColorRead {
    u64 serial, cached_serial;
    u32 surface, cached_surface;
    u32 width, height, x, y, columns, rows;
} BandColorRead;
_Static_assert(sizeof(BandColorRead) == 48, "Color read ABI mismatch");
enum { BAND_READ_RECTANGLE, BAND_READ_CAPTURE, BAND_READ_REUSE };
extern u32 band_color_read_plan(BandColorRead read);

// The transfer must complete before guest memory is read by the CPU.
// Include it in the open command buffer to wait once for both operations.
static int band_vk_capture_color(const vk_eng_obj *source) {
    if (band_vk_retire_submitted()) return 0;
    const VkDeviceSize size = (VkDeviceSize)source->w * source->h * 4;
    vk_buffer *capture = vk_stage_get(&s_vk.tile_capture, size, VK_BUFFER_USAGE_TRANSFER_DST_BIT);
    if (!capture) return 0;
    band_vk_end_pass();
    if (!s_eb_pending && vk_begin()) return 0;

    vk_barrier_image(source->im.img, VK_IMAGE_ASPECT_COLOR_BIT, VK_IMAGE_LAYOUT_GENERAL);
    const VkBufferImageCopy copy = {
        .imageSubresource = { VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1 },
        .imageExtent = { source->w, source->h, 1 }
    };
    pvkCmdCopyImageToBuffer(s_vk.cmd, source->im.img, VK_IMAGE_LAYOUT_GENERAL, capture->buf, 1, &copy);
    const VkBufferMemoryBarrier visible = {
        .sType = VK_STRUCTURE_TYPE_BUFFER_MEMORY_BARRIER,
        .srcAccessMask = VK_ACCESS_TRANSFER_WRITE_BIT,
        .dstAccessMask = VK_ACCESS_HOST_READ_BIT,
        .srcQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED,
        .dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED,
        .buffer = capture->buf, .size = size
    };
    pvkCmdPipelineBarrier(s_vk.cmd, VK_PIPELINE_STAGE_TRANSFER_BIT, VK_PIPELINE_STAGE_HOST_BIT,
                          0, 0, NULL, 1, &visible, 0, NULL);
    if (s_eb_pending ? vk_eng_flush() : vk_submit_and_wait()) return 0;
    vk_invalidate(capture);
    return 1;
}

// The SDK converts the returned rows in place, so the mapped snapshot
// must stay separate from its scratch space throughout a split transfer.
int band_vk_read_tiles(u64 serial, u32 surface, u32 x, u32 y, u32 w, u32 h, void *rows) {
    const vk_eng_obj *source = vk_eng_get(surface, VK_ENG_COLOR);
    if (!source || source->bpp != 4 || !rows) return 0;
    const BandColorRead read = {
        serial, s_vk.tile_serial, surface, s_vk.tile_surface,
        source->w, source->h, x, y, w, h
    };
    switch (band_color_read_plan(read)) {
    case BAND_READ_CAPTURE:
        s_vk.tile_serial = 0;
        if (!band_vk_capture_color(source)) return 0;
        s_vk.tile_surface = surface;
        s_vk.tile_serial = serial;
        break;
    case BAND_READ_REUSE:
        break;
    default:
        return 0;
    }
    for (u32 row = 0; row < h; ++row) {
        const size_t offset = ((size_t)(y + row) * source->w + x) * 4;
        memcpy((u8*)rows + (size_t)row * w * 4, (const u8*)s_vk.tile_capture.ptr + offset, (size_t)w * 4);
    }
    return 1;
}
