#pragma once

// Command buffers and all objects referenced by them share the slot fence.
// Keep the fallback synchronous when a burst exceeds either fixed budget.
enum { BAND_RETIRED_IMAGES = 32, BAND_RETIRED_FRAMEBUFFERS = 64 };
typedef struct BandRetiredTargets {
    VkFramebuffer framebuffers[BAND_RETIRED_FRAMEBUFFERS];
    vk_image images[BAND_RETIRED_IMAGES];
    u32 frame_count, image_count;
} BandRetiredTargets;
