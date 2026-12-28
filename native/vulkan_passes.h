#pragma once

// Owned by the batch recording s_vk.cmd. The SDK flushes before evicting
// framebuffers. Each framebuffer fixes all color views, depth and extent.
static void band_vk_end_pass(void) {
    if (!s_eb.active_pass) return;
    pvkCmdEndRenderPass(s_vk.cmd);
    s_eb.active_pass = VK_NULL_HANDLE;
    s_eb.active_framebuffer = VK_NULL_HANDLE;
    s_eb.recorded.pipeline = 0;
}

static void band_vk_apply_draw_state(VkPipeline pipeline, VkViewport viewport, VkRect2D scissor) {
    BandVkDrawState draw = {
        .viewport = viewport, .scissor = scissor, .stencil_reference = s_e2.stencil_ref & 0xffu
    };
    memcpy(&draw.pipeline, &pipeline, sizeof pipeline);
    memcpy(draw.blend, s_e2.blend_color, sizeof draw.blend);
    memcpy(draw.depth_bounds, s_e2.depth_bounds, sizeof draw.depth_bounds);
    memcpy(draw.depth_bias, s_e2.depth_bias, sizeof draw.depth_bias);
    const BandVkCommands emit = band_vk_draw_commands(&s_eb.recorded, &draw);
    if (emit.pipeline) pvkCmdBindPipeline(s_vk.cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, pipeline);
    if (emit.viewport) pvkCmdSetViewport(s_vk.cmd, 0, 1, &viewport);
    if (emit.scissor) pvkCmdSetScissor(s_vk.cmd, 0, 1, &scissor);
    if (emit.stencil_reference)
        pvkCmdSetStencilReference(s_vk.cmd, VK_STENCIL_FACE_FRONT_AND_BACK, draw.stencil_reference);
    if (emit.blend) pvkCmdSetBlendConstants(s_vk.cmd, draw.blend);
    if (emit.depth_bounds && s_vk.depth_bounds_ok)
        pvkCmdSetDepthBounds(s_vk.cmd, draw.depth_bounds[0], draw.depth_bounds[1]);
    if (emit.depth_bias) pvkCmdSetDepthBias(s_vk.cmd, draw.depth_bias[0], 0.0f, draw.depth_bias[1]);
    s_eb.recorded = draw;
    if (s_vk.trace_batches) {
        s_vk.state_commands += emit.pipeline + emit.viewport + emit.scissor + emit.stencil_reference +
            emit.blend + (emit.depth_bounds && s_vk.depth_bounds_ok) + emit.depth_bias;
        s_vk.state_candidates += s_vk.depth_bounds_ok ? 7u : 6u;
    }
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
