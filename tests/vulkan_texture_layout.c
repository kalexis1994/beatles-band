#include <assert.h>

typedef unsigned VkImage;
typedef unsigned VkImageAspectFlags;
enum { DEPTH_STENCIL = 6 };
enum { VK_IMAGE_ASPECT_COLOR_BIT = 1, VK_IMAGE_LAYOUT_UNDEFINED = 0 };
static unsigned s_eb_pending, begins, transitions, waits, flushes;
static int batching = 1, active_pass, retire_error, begin_error, flush_error;

static int band_vk_retire_submitted(void) { return retire_error; }
static int vk_eb_active(void) { return batching; }
static void band_vk_end_pass(void) { active_pass = 0; }
static unsigned vk_eb_max(void) { return 3; }
static int vk_begin(void) {
    assert(!s_eb_pending && !active_pass);
    ++begins;
    return begin_error;
}
static void vk_barrier_image(VkImage image, unsigned aspect, unsigned layout) {
    assert(!active_pass && image == transitions + 1);
    assert(aspect == (image == 3 ? DEPTH_STENCIL : VK_IMAGE_ASPECT_COLOR_BIT));
    assert(layout == VK_IMAGE_LAYOUT_UNDEFINED);
    ++transitions;
}
static int vk_submit_and_wait(void) { ++waits; return 0; }
static int vk_eng_flush(void) {
    assert(s_eb_pending == vk_eb_max());
    s_eb_pending = 0;
    ++flushes;
    return flush_error;
}

#include "vulkan_texture_layout.h"

int main(void) {
    assert(!band_vk_initialize_texture(1));
    active_pass = 1;
    assert(!band_vk_begin_image(2, VK_IMAGE_ASPECT_COLOR_BIT));
    // The clear must be recorded outside the pass and before the batch
    // can reach its limit. No submission is required between attachments.
    assert(!active_pass && s_eb_pending == 1 && !flushes);
    assert(!band_vk_finish_image());
    assert(begins == 1 && s_eb_pending == 2 && !waits && !flushes);
    assert(!band_vk_begin_image(3, DEPTH_STENCIL));
    assert(s_eb_pending == 2 && !flushes);
    assert(!band_vk_finish_image());
    assert(flushes == 1 && !s_eb_pending && !waits);
    batching = 0;
    assert(!band_vk_initialize_texture(4));
    assert(begins == 2 && waits == 1 && !s_eb_pending);
    batching = 1;
    retire_error = -1;
    assert(band_vk_initialize_texture(5) && begins == 2);
    retire_error = 0;
    begin_error = -1;
    assert(band_vk_initialize_texture(5) && transitions == 4 && !s_eb_pending);
    begin_error = 0;
    s_eb_pending = 2;
    flush_error = -1;
    assert(band_vk_initialize_texture(5) && flushes == 2);
    return 0;
}
