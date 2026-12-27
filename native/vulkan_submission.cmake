# The SDK uses one graphics batch and a separate ring of present commands.
# Retain s_eb_pending after async submission: every existing destruction,
# readback and shutdown barrier must still retire this batch before proceeding.
band_vk_replace("    VkFence          fence;" "    VkFence          fence;\n    int batch_in_flight;")
band_vk_replace("X(vkResetFences) X(vkQueueSubmit)" "X(vkResetFences) X(vkGetFenceStatus) X(vkQueueSubmit)")
band_vk_replace("static int vk_submit_and_wait(void)" "static int band_vk_submit(void)")
band_vk_replace([=[    VK_CHECK(vk_queue_submit(&si, s_vk.fence), "vkQueueSubmit");]=] [=[    VK_CHECK(vk_queue_submit(&si, s_vk.fence), "vkQueueSubmit");
    return 0;
}

static int band_vk_wait(void)
{]=])
band_vk_replace("static void vk_barrier_image_on(VkCommandBuffer cb,"
    "#include \"vulkan_submission.h\"\nstatic void vk_barrier_image_on(VkCommandBuffer cb,")
band_vk_replace("    if (s_eb_pending) vk_eng_flush();   /* the present records on its own buffer */"
    "    if (band_vk_prepare_present(vk_present_direct_wanted())) return;")

# Retire before allocating descriptors, writing staging memory or appending
# commands. Non-batched operations already flush pending work in vk_begin.
band_vk_replace("static int vk_eb_active(void) { return s_eb.on == 1; }"
    "static int vk_eb_active(void) { return !band_vk_retire_submitted() && s_eb.on == 1; }")
band_vk_replace("    if (s_eb.on >= 0) return s_eb.on;"
    "    if (band_vk_retire_submitted()) return 0;\n    if (s_eb.on >= 0) return s_eb.on;")

# Submit the readback in the producer's batch. Return the fence result
# so an unsuccessful submission can never publish a cached image.
band_vk_replace("static void vk_eng_flush(void);" "static int vk_eng_flush(void);")
band_vk_replace([=[static void vk_eng_flush(void)
{
    if (!s_eb_pending) return;]=] [=[static int vk_eng_flush(void)
{
    if (!s_eb_pending) return 0;]=])
band_vk_replace("    vk_submit_and_wait();\n    s_eb.vb_head"
    "    const int result = band_vk_complete_batch();\n    if (result) return result;\n    s_eb.vb_head")
band_vk_replace("s_eb.draws, s_eb.passes, s_eb.flushes);"
    "s_eb.draws, s_eb.passes, s_eb.flushes);\n    return 0;")
