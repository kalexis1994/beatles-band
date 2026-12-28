#pragma once

typedef struct {
    uint64_t pipeline;
    VkViewport viewport;
    VkRect2D scissor;
    float blend[4], depth_bounds[2], depth_bias[2];
    uint32_t stencil_reference;
} BandVkDrawState;

typedef struct {
    uint8_t pipeline, viewport, scissor, blend, depth_bounds, depth_bias, stencil_reference;
} BandVkCommands;

_Static_assert(sizeof(VkPipeline) == sizeof(uint64_t) && sizeof(VkViewport) == 24 &&
               sizeof(VkRect2D) == 16 && sizeof(BandVkDrawState) == 88 &&
               sizeof(BandVkCommands) == 7, "Review the Vulkan draw state ABI");
extern BandVkCommands band_vk_draw_commands(const BandVkDrawState*, const BandVkDrawState*);
