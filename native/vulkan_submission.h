#pragma once

static int band_vk_rotate_batch(void);

static int band_vk_wait_graphics(VkFence fence) {
    if (pvkGetFenceStatus(s_vk.device, fence) == VK_SUCCESS) return 0;
    if (!s_vk.trace_batches) return band_vk_wait(fence);
    const double start = vk_now_seconds();
    const int result = band_vk_wait(fence);
    s_vk.blocked_seconds += vk_now_seconds() - start;
    ++s_vk.blocking_waits;
    return result;
}

static int band_vk_wait_spare(void) {
    if (!s_vk.spare_busy) return 0;
    if (band_vk_wait_graphics(s_vk.spare_fence)) return -1;
    s_vk.spare_busy = 0;
    return 0;
}

static int vk_submit_and_wait(void) {
    if (band_vk_submit()) return -1;
    if (band_vk_wait_graphics(s_vk.fence)) return -1;
    // Both submissions use the same graphics queue. A later fence covers
    // all preceding submissions, including any earlier graphics slot.
    s_vk.spare_busy = 0;
    return 0;
}

// Both the next graphics command buffer and the presentation blit begin
// with an ordering barrier on this queue. Only the retired slot is reused.
static int band_vk_submit_recording(void) {
    if (!s_eb_pending) return 0;
    if (s_vk.batch_in_flight) return 0;
    band_vk_end_pass();
    if (band_vk_submit()) return -1;
    s_vk.batch_in_flight = 1;
    if (s_vk.spare_cmd && band_vk_rotate_batch()) return -1;
    if (s_vk.trace_batches && ++s_vk.direct_batches % 240 == 0) {
        VK_LOG("graphics slots=%u direct=%llu waits=%llu blocked_ms=%.3f\n",
               s_vk.spare_cmd ? 2u : 1u, s_vk.direct_batches, s_vk.blocking_waits,
               s_vk.blocked_seconds * 1000.0);
    }
    return 0;
}

static int band_vk_prepare_present(int direct) {
    return direct ? band_vk_submit_recording() : vk_eng_flush();
}

// Hitting a draw or ring limit has no CPU consumer. Leave explicit flushes,
// readbacks and releases synchronous, including the single-buffer fallback.
static int band_vk_continue_drawing(void) {
    return s_vk.spare_cmd ? band_vk_submit_recording() : vk_eng_flush();
}

static int band_vk_complete_batch(void) {
    if (!s_vk.batch_in_flight) return vk_submit_and_wait();
    if (band_vk_wait_graphics(s_vk.fence)) return -1;
    s_vk.spare_busy = 0;
    s_vk.batch_in_flight = 0;
    return 0;
}

static int band_vk_retire_submitted(void) {
    return s_vk.batch_in_flight ? vk_eng_flush() : 0;
}
