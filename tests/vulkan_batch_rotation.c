#include <assert.h>
#include <stdint.h>

typedef uint64_t VkDeviceSize;
typedef unsigned VkCommandBuffer, VkFence, VkDescriptorPool;
enum { VK_SUCCESS = 0 };
#define VK_LOG(...) ((void)0)

static struct {
    unsigned device, cmd, fence, spare_cmd, spare_fence, spare_descriptors;
    int batch_in_flight, spare_busy, upper_range, present_order, trace_batches;
    unsigned long long direct_batches, blocking_waits;
    double blocked_seconds;
} s_vk;
static struct {
    unsigned pool, sets, flushes;
    VkDeviceSize vb_head, ib_head, ub_head, sb_head;
} s_eb;
static unsigned s_eb_pending, submitted, waited, reset_pool, completed;
static int fail_wait, fail_reset;
static unsigned collections;
static void band_vk_collect_targets(unsigned slot) {
    assert(slot != (unsigned)s_vk.upper_range && !s_vk.spare_busy);
    ++collections;
}

static double vk_now_seconds(void) { return 0; }
static void band_vk_end_pass(void) {}
static int band_vk_submit(void) {
    assert(!s_vk.batch_in_flight);
    submitted = s_vk.fence;
    return 0;
}
static int pvkGetFenceStatus(unsigned device, VkFence fence) {
    assert(device == 1);
    return completed == fence ? VK_SUCCESS : 1;
}
static int band_vk_wait(VkFence fence) {
    waited = fence;
    return fail_wait;
}
static int pvkResetDescriptorPool(unsigned device, VkDescriptorPool pool, unsigned flags) {
    assert(device == 1 && !flags && pool != s_eb.pool && !s_vk.spare_busy);
    reset_pool = pool;
    return fail_reset;
}
static int vk_eng_flush(void);
#include "vulkan_submission.h"
#include "vulkan_batch_rotation.h"

static int vk_eng_flush(void) {
    if (!s_eb_pending) return band_vk_wait_spare();
    s_eb_pending = 0;
    return band_vk_complete_batch();
}

int main(void) {
    s_vk.device = 1;
    s_vk.cmd = 10;
    s_vk.fence = 11;
    s_eb.pool = 12;
    VkDeviceSize head = 0;
    assert(band_vk_reserve_range(&head, 64, 64, 1) == 0);
    s_eb_pending = 1;
    assert(!band_vk_prepare_present(1) && s_vk.batch_in_flight && !waited);
    assert(!band_vk_retire_submitted() && waited == 11);

    // A single graphics buffer cannot be reused before completion.
    s_eb_pending = 512;
    waited = 0;
    assert(!band_vk_continue_drawing() && waited == 11 && !s_eb_pending);

    s_vk.spare_cmd = 20;
    s_vk.spare_fence = 21;
    s_vk.spare_descriptors = 22;
    waited = 0;
    head = 0;
    assert(band_vk_reserve_range(&head, 64, 32, 16) == 0);
    assert(band_vk_reserve_range(&head, 64, 1, 1) == UINT64_MAX && head == 32);
    s_eb_pending = 3;
    s_eb.vb_head = s_eb.ib_head = s_eb.ub_head = s_eb.sb_head = 16;
    s_eb.sets = 2;
    // Crossing a draw limit must not wait on the just-submitted buffer.
    assert(!band_vk_continue_drawing());
    assert(submitted == 11 && !waited && reset_pool == 22 && s_eb.pool == 22);
    assert(collections == 1);
    assert(s_vk.spare_busy && s_vk.cmd == 20 && !s_eb_pending && s_vk.present_order);
    assert(!s_eb.sets && !s_eb.vb_head && !s_eb.ib_head && !s_eb.ub_head && !s_eb.sb_head);
    assert(band_vk_reserve_range(&s_eb.ub_head, 64, 9, 8) == 32);
    assert(band_vk_reserve_range(&s_eb.ub_head, 64, 16, 16) == 48);
    assert(band_vk_reserve_range(&s_eb.ub_head, 64, UINT64_MAX, 8) == UINT64_MAX);
    // An exact fit reaches presentation with no pending draws. Do not
    // submit twice or release the in-flight descriptors.
    assert(!band_vk_prepare_present(1) && !waited && s_vk.spare_busy);
    assert(collections == 1 && submitted == 11 && s_eb.pool == 22);
    s_eb_pending = 1;
    assert(!band_vk_prepare_present(1));
    assert(submitted == 21 && waited == 11 && reset_pool == 12 && s_vk.cmd == 10);
    assert(!s_vk.upper_range && s_vk.spare_busy);

    // Explicit flushes must cover queued work even when recording is empty.
    assert(!band_vk_prepare_present(0) && waited == 21 && !s_vk.spare_busy);
    s_eb_pending = 1;
    assert(!band_vk_prepare_present(1));
    completed = 11;
    waited = 0;
    s_eb_pending = 1;
    assert(!band_vk_prepare_present(1) && !waited);
    s_eb_pending = 1;
    fail_wait = -1;
    unsigned before = collections;
    assert(band_vk_continue_drawing() && waited == 21);
    assert(collections == before);
    assert(s_vk.spare_busy && s_vk.batch_in_flight && s_vk.cmd == 10 && reset_pool == 12);
    fail_wait = 0;
    completed = 0;
    assert(!band_vk_retire_submitted() && waited == 11 && !s_vk.spare_busy);
    fail_reset = -1;
    s_eb_pending = 1;
    assert(band_vk_prepare_present(1) && s_vk.cmd == 10 && s_vk.batch_in_flight);
    assert(!band_vk_retire_submitted());
    s_eb_pending = 1;
    assert(!band_vk_prepare_present(0) && submitted == 11 && waited == 11);
    return 0;
}
