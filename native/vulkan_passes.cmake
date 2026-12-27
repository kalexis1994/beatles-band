# A command buffer can keep its graphics pass across changes of pipeline,
# viewport, textures and constants. Every non-draw operation that can join
# the same batch must end the pass before issuing transfers or barriers.
band_vk_replace("    unsigned long long draws, flushes;" [=[
    VkRenderPass active_pass;
    VkFramebuffer active_framebuffer;
    unsigned long long draws, flushes, passes;]=])
band_vk_replace("static void vk_eng_flush(void);"
    "static void vk_eng_flush(void);\nstatic void band_vk_end_pass(void);")
band_vk_replace("static int vk_eb_on(void)"
    "#include \"vulkan_passes.h\"\nstatic int vk_eb_on(void)")

foreach(boundary IN ITEMS
    "    VkClearColorValue v;\n    memcpy(v.float32, rgba, sizeof v.float32);"
    "    VkClearDepthStencilValue d = { depth_value, stencil };"
    "    if (!rc && batch) vk_cmd_after_everything(s_vk.cmd);"
    "    vk_cmd_after_everything(s_vk.cmd);\n    region->bufferOffset = off;"
    "    s_eb_pending = 0;")
    band_vk_replace("${boundary}" "    band_vk_end_pass();\n${boundary}")
endforeach()

band_vk_replace([=[        /* Earlier draws of this batch may have rendered what this one samples
         * or blends over: order it after all of them. */
        vk_cmd_after_everything(s_vk.cmd);]=] "")
band_vk_replace([=[    /* Everything submitted before is complete (each submission is waited
     * on); this orders memory for the surfaces this draw touches. */
    for (u32 i = 0; i < n; i++)
        vk_barrier_image(s_eobj[s_eng_bound.rt[i]].im.img, VK_IMAGE_ASPECT_COLOR_BIT, VK_IMAGE_LAYOUT_GENERAL);
    VkRenderPassBeginInfo rbi = { .sType = VK_STRUCTURE_TYPE_RENDER_PASS_BEGIN_INFO,
                                  .renderPass = rp, .framebuffer = fb,
                                  .renderArea = { { 0, 0 }, { w, h } } };
    pvkCmdBeginRenderPass(s_vk.cmd, &rbi, VK_SUBPASS_CONTENTS_INLINE);]=]
    "    band_vk_begin_pass(rp, fb, n, w, h, batched);")
band_vk_replace([=[    pvkCmdEndRenderPass(s_vk.cmd);
    if (!batched) { vk_submit_and_wait(); return; }]=]
    "    if (!batched) { band_vk_end_pass(); vk_submit_and_wait(); return; }")
band_vk_replace([=[VK_LOG("draw batching: %llu draws in %llu submissions\n", s_eb.draws, s_eb.flushes);]=]
    [=[VK_LOG("draw batching: %llu draws in %llu passes and %llu submissions\n", s_eb.draws, s_eb.passes, s_eb.flushes);]=])
