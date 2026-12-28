// Model slot ownership without a device. The old target, both of its views
// and its framebuffer must outlive the SDK handle that names the replacement.
#include <assert.h>
#include <string.h>
typedef unsigned u32, VkFramebuffer;
typedef struct { u32 img, mem, view; } vk_image;
#include "vulkan_retirement.h"

enum { VK_ENG_MAX_OBJ = 8, VK_ENG_COLOR = 1, VK_ENG_VIEW = 4, RSX_BE_MAX_COLOR_TARGETS = 4 };
typedef struct {
    u32 kind, surface, snapshot, packed_source;
    vk_image im;
} vk_eng_obj;
static vk_eng_obj s_eobj[VK_ENG_MAX_OBJ];
static struct {
    unsigned device, spare_cmd, spare_busy, batch_in_flight, upper_range, tile_surface, tile_serial;
    BandRetiredTargets retired[2];
} s_vk;
static struct { int pt; } s_vpt;
static struct {
    unsigned fb_count;
    struct { unsigned key[5]; VkFramebuffer fb; } fb[3];
} s_e2;
static unsigned s_eb_pending, pass, order;
static void band_vk_end_pass(void) { pass = 0; }
static vk_eng_obj *vk_eng_get(u32 handle, int kind) {
    return handle < VK_ENG_MAX_OBJ && s_eobj[handle].kind == kind ? &s_eobj[handle] : NULL;
}
#define pvkDestroyFramebuffer(device, fb, allocator) assert((fb) == 20 && ++order == 1)
#define pvkDestroyImageView(device, view, allocator) assert((view) == ++order + 20)
#define pvkDestroyImage(device, image, allocator) assert((image) == 25 && ++order == 5)
#define pvkFreeMemory(device, memory, allocator) assert((memory) == 26 && ++order == 6)
#include "vulkan_target_lifetime.h"

int main(void) {
    s_eobj[1] = (vk_eng_obj){ .kind = VK_ENG_COLOR, .im = {25, 26, 24} };
    s_eobj[2] = (vk_eng_obj){ .kind = VK_ENG_VIEW, .surface = 1, .im.view = 22 };
    s_eobj[3] = (vk_eng_obj){ .kind = VK_ENG_VIEW, .surface = 1, .im.view = 23 };
    s_e2.fb_count = 2;
    s_e2.fb[0].key[1] = 1;
    s_e2.fb[0].fb = 20;
    s_e2.fb[1].key[0] = 4;
    s_e2.fb[1].fb = 30;
    s_vk.tile_surface = s_vk.tile_serial = pass = 1;
    assert(!band_vk_retire_color(1));
    s_vk.spare_cmd = s_eb_pending = 1;
    s_vk.retired[0].image_count = BAND_RETIRED_IMAGES - 2;
    assert(!band_vk_retire_color(1) && pass && s_eobj[2].kind && s_e2.fb_count == 2);
    s_vk.retired[0].image_count = 0;
    assert(band_vk_retire_color(1) && !pass && !order && !s_vk.tile_serial);
    assert(!s_eobj[1].kind && !s_eobj[2].kind && !s_eobj[3].kind);
    assert(s_e2.fb_count == 1 && s_e2.fb[0].fb == 30);
    s_eobj[1] = (vk_eng_obj){ .kind = VK_ENG_COLOR, .im = {31, 32, 33} };
    band_vk_collect_targets(1);
    assert(!order);
    band_vk_collect_targets(0);
    band_vk_collect_targets(0);
    assert(order == 6 && s_eobj[1].im.img == 31);
    s_eb_pending = 0;
    s_vk.upper_range = 1;
    assert(!band_vk_retire_color(1));
    s_vk.spare_busy = 1;
    s_vpt.pt = 1;
    assert(!band_vk_retire_color(1));
    s_vpt.pt = 0;
    assert(band_vk_retire_color(1));
    band_vk_collect_targets(0);
    assert(!s_eobj[1].kind && s_vk.retired[1].image_count == 1);
    assert(s_vk.retired[1].images[0].img == 31 && order == 6);
    return 0;
}
