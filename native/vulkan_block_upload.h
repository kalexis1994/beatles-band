#pragma once

typedef struct BandBlockUpload {
    u32 bytes, offsets[14];
} BandBlockUpload;
_Static_assert(sizeof(BandBlockUpload) == 60, "Block upload ABI mismatch");
extern BandBlockUpload band_vulkan_block_upload(u32, u32, u32, u32, u32);

// Borrow guest memory only until the copy into this slot's coherent ring.
// A miss must leave the current recording intact for the SDK fallback.
int band_vk_upload_blocks(u32 texture, const u8 *source, u32 span, u32 levels) {
    const vk_eng_obj *target = vk_eng_get(texture, VK_ENG_TEXTURE);
    if (!target || !target->block || target->cube || target->mips != levels ||
        !vk_eb_active() || s_vk.batch_in_flight) return 0;
    const double start = s_vk.trace_batches ? vk_now_seconds() : 0;
    const BandBlockUpload plan = band_vulkan_block_upload(
        target->w, target->h, target->block, levels, span);
    if (!plan.bytes) return 0;

    VkDeviceSize head = s_eb.sb_head;
    const VkDeviceSize base = vk_eb_take(&head, VK_EB_SB_BYTES, plan.bytes, 16u);
    if (base == (VkDeviceSize)-1) return 0;
    if (!s_eb_pending && vk_begin()) return 0;
    band_vk_end_pass();
    s_eb.sb_head = head;
    memcpy((u8 *)s_eb.sb.ptr + base, source, plan.bytes);

    VkBufferImageCopy regions[14];
    for (u32 mip = 0; mip < levels; ++mip) {
        const u32 w = target->w >> mip, h = target->h >> mip;
        regions[mip] = (VkBufferImageCopy){
            .bufferOffset = base + plan.offsets[mip],
            .imageSubresource = { VK_IMAGE_ASPECT_COLOR_BIT, mip, 0, 1 },
            .imageExtent = { w ? w : 1, h ? h : 1, 1 }
        };
    }
    // The previous draw can still read an in-place replacement. Scope the
    // dependency to this image and publish all levels together.
    const VkImage image = target->im.img;
    vk_barrier_image(image, VK_IMAGE_ASPECT_COLOR_BIT, VK_IMAGE_LAYOUT_GENERAL);
    pvkCmdCopyBufferToImage(s_vk.cmd, s_eb.sb.buf, image, VK_IMAGE_LAYOUT_GENERAL, levels, regions);
    vk_barrier_image(image, VK_IMAGE_ASPECT_COLOR_BIT, VK_IMAGE_LAYOUT_GENERAL);
    vk_eb_recorded();
    if (s_vk.trace_batches) {
        s_vk.upload_seconds += vk_now_seconds() - start;
        s_vk.upload_bytes += plan.bytes;
        ++s_vk.block_uploads;
        s_vk.block_levels += levels;
    }
    return 1;
}
