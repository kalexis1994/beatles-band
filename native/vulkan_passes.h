#pragma once

// Owned by the batch recording s_vk.cmd. The SDK flushes before evicting
// framebuffers. Each framebuffer fixes all color views, depth and extent.
static void band_vk_end_pass(void) {
    if (!s_eb.active_pass) return;
    pvkCmdEndRenderPass(s_vk.cmd);
    s_eb.active_pass = VK_NULL_HANDLE;
    s_eb.active_framebuffer = VK_NULL_HANDLE;
}

static void band_vk_begin_pass(VkRenderPass pass, VkFramebuffer framebuffer,
                               u32 count, u32 width, u32 height, int batched) {
    // The draw engine already snapshots attachment feedback before binding
    // textures. Copies close this pass, so only attachment-local ordering
    // (color blending, depth and stencil) remains within a run of draws.
    if (batched && s_eb.active_pass == pass && s_eb.active_framebuffer == framebuffer)
        return;

    band_vk_end_pass();
    if (batched) {
        vk_cmd_after_everything(s_vk.cmd);
        s_eb.passes++;
    }
    for (u32 i = 0; i < count; i++)
        vk_barrier_image(s_eobj[s_eng_bound.rt[i]].im.img,
                         VK_IMAGE_ASPECT_COLOR_BIT, VK_IMAGE_LAYOUT_GENERAL);

    const VkRenderPassBeginInfo info = {
        .sType = VK_STRUCTURE_TYPE_RENDER_PASS_BEGIN_INFO,
        .renderPass = pass, .framebuffer = framebuffer,
        .renderArea = { { 0, 0 }, { width, height } }
    };
    pvkCmdBeginRenderPass(s_vk.cmd, &info, VK_SUBPASS_CONTENTS_INLINE);
    s_eb.active_pass = pass;
    s_eb.active_framebuffer = framebuffer;
}
