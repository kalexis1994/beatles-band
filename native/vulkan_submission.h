#pragma once

static int vk_submit_and_wait(void) {
    if (band_vk_submit()) return -1;
    return band_vk_wait();
}

// The present uses its own command buffer and starts with a GPU barrier
// on this same queue. No draw descriptors or upload rings are reused here.
static int band_vk_prepare_present(int direct) {
    if (!s_eb_pending) return 0;
    if (!direct) return vk_eng_flush();
    if (s_vk.batch_in_flight) return 0;
    band_vk_end_pass();
    if (band_vk_submit()) return -1;
    s_vk.batch_in_flight = 1;
    return 0;
}

static int band_vk_complete_batch(void) {
    if (!s_vk.batch_in_flight) return vk_submit_and_wait();
    if (pvkGetFenceStatus(s_vk.device, s_vk.fence) != VK_SUCCESS && band_vk_wait())
        return -1;
    s_vk.batch_in_flight = 0;
    return 0;
}

static int band_vk_retire_submitted(void) {
    return s_vk.batch_in_flight ? vk_eng_flush() : 0;
}
