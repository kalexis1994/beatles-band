# The active handles stay at their SDK locations. The other slot owns the
# previous graphics submission independently of the presentation ring.
band_vk_replace("typedef struct vk_state {" [=[#include "vulkan_retirement.h"
typedef struct vk_state {
    BandRetiredTargets retired[2];]=])
band_vk_replace("static void vk_eng_color_target_release(void* user, u32 handle)"
    "static int band_vk_retire_color(u32 handle);\nstatic void vk_eng_color_target_release(void* user, u32 handle)")
band_vk_replace("    if (vk_eng_release_kind_ok(handle, 1, 0)) vk_eng_release(user, handle);"
    "    if (vk_eng_release_kind_ok(handle, 1, 0) && !band_vk_retire_color(handle)) vk_eng_release(user, handle);")
band_vk_replace("static void vk_eng_drop_framebuffers(void)\n{"
    "#include \"vulkan_target_lifetime.h\"\nstatic void vk_eng_drop_framebuffers(void)\n{")
band_vk_replace("    VkFence          fence;" [=[    VkFence          fence;
    int batch_in_flight;
    VkCommandBuffer spare_cmd;
    VkFence spare_fence;
    VkDescriptorPool spare_descriptors;
    int spare_busy, upper_range;
    int trace_batches;
    double present_slot_seconds;
    unsigned long long direct_batches, blocking_waits;
    double blocked_seconds;]=])
band_vk_replace("X(vkResetFences) X(vkQueueSubmit)" "X(vkResetFences) X(vkGetFenceStatus) X(vkQueueSubmit)")
band_vk_replace("X(vkAllocateCommandBuffers)" "X(vkAllocateCommandBuffers) X(vkFreeCommandBuffers)")
band_vk_replace("static int vk_submit_and_wait(void)" "static int band_vk_submit(void)")
band_vk_replace([=[    VK_CHECK(vk_queue_submit(&si, s_vk.fence), "vkQueueSubmit");]=] [=[    VK_CHECK(vk_queue_submit(&si, s_vk.fence), "vkQueueSubmit");
    return 0;
}

static int band_vk_wait(VkFence fence)
{]=])
band_vk_replace("pvkWaitForFences(s_vk.device, 1, &s_vk.fence, VK_TRUE, UINT64_MAX)"
    "pvkWaitForFences(s_vk.device, 1, &fence, VK_TRUE, UINT64_MAX)")
band_vk_replace("    if (s_eb_pending) vk_eng_flush();\n    VK_CHECK(pvkResetCommandBuffer(s_vk.cmd, 0),"
    "    if (s_eb_pending && vk_eng_flush()) return -1;\n    VK_CHECK(pvkResetCommandBuffer(s_vk.cmd, 0),")
band_vk_replace("static void vk_barrier_image_on(VkCommandBuffer cb,"
    "#include \"vulkan_submission.h\"\nstatic void vk_barrier_image_on(VkCommandBuffer cb,")
band_vk_replace("    if (s_eb_pending) vk_eng_flush();   /* the present records on its own buffer */"
    "    if (band_vk_prepare_present(vk_present_direct_wanted())) return;")
band_vk_replace("    if (s_vk.present_busy[slot]) {" [=[    s_vk.present_slot_seconds = 0;
    if (s_vk.present_busy[slot]) {
        const double slot_start = s_vk.trace_batches ? vk_now_seconds() : 0;]=])
band_vk_replace("        __atomic_store_n(&s_vk.present_busy[slot], 0, __ATOMIC_RELEASE);" [=[        if (s_vk.trace_batches) s_vk.present_slot_seconds = vk_now_seconds() - slot_start;
        __atomic_store_n(&s_vk.present_busy[slot], 0, __ATOMIC_RELEASE);]=])
band_vk_replace("    VkSemaphore acquire = VK_NULL_HANDLE;"
    "    double acquire_seconds = 0;\n    VkSemaphore acquire = VK_NULL_HANDLE;")
band_vk_replace("        acquire = s_vk.present_acquire[slot];"
    "        acquire = s_vk.present_acquire[slot];\n        const double acquire_start = s_vk.trace_batches ? vk_now_seconds() : 0;")
band_vk_replace("        if (window) vk_record_window_blit(cb, idx);" [=[        if (s_vk.trace_batches) acquire_seconds = vk_now_seconds() - acquire_start;
        if (window) vk_record_window_blit(cb, idx);]=])
band_vk_replace([=[        VkResult r = vk_queue_present(&pi);
        if (r == VK_ERROR_OUT_OF_DATE_KHR]=] [=[        const double present_start = s_vk.trace_batches ? vk_now_seconds() : 0;
        VkResult r = vk_queue_present(&pi);
        if (s_vk.trace_batches && (r == VK_SUCCESS || r == VK_SUBOPTIMAL_KHR)) {
            const double accepted = vk_now_seconds();
            extern void band_trace_vulkan_present(double, double, double, double, double);
            band_trace_vulkan_present(accepted, s_vk.blocked_seconds, s_vk.present_slot_seconds,
                                      acquire_seconds, accepted - present_start);
        }
        if (r == VK_SUCCESS || r == VK_SUBOPTIMAL_KHR) {
            extern void band_performance_presented(uint32_t, float);
            band_performance_presented(0, 0.f);
        }
        if (r == VK_ERROR_OUT_OF_DATE_KHR]=])

# The pool already holds this many sets. Keep the SDK's explicit limit
# override for comparisons and leave the ring and descriptor checks intact.
band_vk_replace("    s_eb.max_draws = m && atoi(m) > 0 ? (u32)atoi(m) : 512u;"
    "    s_eb.max_draws = m && atoi(m) > 0 ? (u32)atoi(m) : VK_EB_MAX_SETS;")
band_vk_replace("    s_eb.draws++;\n    if (++s_eb_pending >= s_eb.max_draws) vk_eng_flush();"
    "    s_eb.draws++;\n    if (++s_eb_pending >= s_eb.max_draws) band_vk_continue_drawing();")
band_vk_replace("            if (tries || !s_eb_pending) { batched = 0; break; }\n            vk_eng_flush();"
    "            if (tries || !s_eb_pending) { batched = 0; break; }\n            if (band_vk_continue_drawing()) return;")

# Retain the original single-buffer path when the second slot is unavailable.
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
    if (!s_eb_pending) return band_vk_wait_spare();]=])
band_vk_replace("    vk_submit_and_wait();\n    s_eb.vb_head"
    "    const int result = band_vk_complete_batch();\n    if (result) return result;\n    s_eb.vb_head")
band_vk_replace("s_eb.draws, s_eb.passes, s_eb.flushes);"
    "s_eb.draws, s_eb.passes, s_eb.flushes);\n    return 0;")

band_vk_replace("static int vk_eb_on(void)"
    "#include \"vulkan_batch_slots.h\"\nstatic int vk_eb_on(void)")
band_vk_replace("    s_eb.on = 1;" "    band_vk_open_spare(&pci);\n    s_eb.on = 1;")
band_vk_replace("    vk_destroy_buffer(&s_eb.vb);"
    "    band_vk_close_spare();\n    vk_destroy_buffer(&s_eb.vb);")
band_vk_replace([=[    const VkDeviceSize at = (*head + align - 1u) / align * align;
    if (at + bytes > cap) return (VkDeviceSize)-1;
    *head = at + bytes;
    return at;]=] "    return band_vk_reserve_range(head, cap, bytes, align);")
