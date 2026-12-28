#pragma once
#include "vulkan_retirement.h"

// Called only after the owning slot's fence or the shutdown drain. All
// earlier presentation blits read on the same queue before that submission.
static void band_vk_collect_targets(unsigned slot) {
    BandRetiredTargets *retired = &s_vk.retired[slot];
    for (u32 i = 0; i < retired->frame_count; ++i)
        pvkDestroyFramebuffer(s_vk.device, retired->framebuffers[i], NULL);
    for (u32 i = 0; i < retired->image_count; ++i) {
        const vk_image image = retired->images[i];
        if (image.view) pvkDestroyImageView(s_vk.device, image.view, NULL);
        if (image.img) pvkDestroyImage(s_vk.device, image.img, NULL);
        if (image.mem) pvkFreeMemory(s_vk.device, image.mem, NULL);
    }
    retired->frame_count = retired->image_count = 0;
}

static int band_vk_framebuffer_uses_color(u32 index, u32 handle) {
    for (u32 i = 0; i < RSX_BE_MAX_COLOR_TARGETS; ++i)
        if (s_e2.fb[index].key[i] == handle) return 1;
    return 0;
}

// Invalidate SDK handles immediately so a replacement cannot find the old
// framebuffer. Preserve Vulkan objects through the last recorded reader.
static int band_vk_retire_color(u32 handle) {
    if (!s_vk.spare_cmd || s_vk.batch_in_flight || s_vpt.pt) return 0;
    if (!s_eb_pending && !s_vk.spare_busy) return 0;
    vk_eng_obj *target = vk_eng_get(handle, VK_ENG_COLOR);
    if (!target || target->snapshot || target->packed_source) return 0;
    BandRetiredTargets *retired = &s_vk.retired[s_vk.upper_range];
    u32 views[BAND_RETIRED_IMAGES], count = 0;
    if (retired->image_count == BAND_RETIRED_IMAGES) return 0;
    for (u32 i = 1; i < VK_ENG_MAX_OBJ; ++i) {
        if (s_eobj[i].kind != VK_ENG_VIEW || s_eobj[i].surface != handle) continue;
        if (retired->image_count + count + 1 >= BAND_RETIRED_IMAGES) return 0;
        views[count++] = i;
    }
    u32 frames = 0;
    for (u32 i = 0; i < s_e2.fb_count; ++i)
        frames += band_vk_framebuffer_uses_color(i, handle);
    if (frames + retired->frame_count > BAND_RETIRED_FRAMEBUFFERS) return 0;

    // Between batches the previous graphics fence may precede a present
    // reading this image. Keep it on the next submission's slot as well.
    if (s_eb_pending) band_vk_end_pass();
    for (u32 i = s_e2.fb_count; frames && i > 0; --i) {
        if (!band_vk_framebuffer_uses_color(i - 1, handle)) continue;
        retired->framebuffers[retired->frame_count++] = s_e2.fb[i - 1].fb;
        s_e2.fb[i - 1] = s_e2.fb[--s_e2.fb_count];
        --frames;
    }
    for (u32 i = 0; i < count; ++i) {
        vk_eng_obj *view = &s_eobj[views[i]];
        retired->images[retired->image_count++] = view->im;
        memset(view, 0, sizeof *view);
    }
    if (s_vk.tile_surface == handle) s_vk.tile_serial = 0;
    retired->images[retired->image_count++] = target->im;
    memset(target, 0, sizeof *target);
    return 1;
}
