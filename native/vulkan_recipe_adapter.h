#pragma once

_Static_assert(VK_ENG_TOPOLOGIES == 5 && VK_GUEST_ATTRS == 16 && RSX_BE_MAX_COLOR_TARGETS == 4,
               "Review Vulkan recipe limits");

// Only the attribute count and stride enter the Vulkan input layout. The
// engine supplies packed float4 attributes in ascending slot order.
static u32 band_vk_build_recipe(const BandVkParameters* params, const char* vertex,
                                const char* fragment, u32 mask)
{
    const rsx_vertex_layout_plan layout = { .count = params->attributes, .stride = params->stride };
    const u32 handle = band_vk_create_modules(NULL, vertex, fragment, &params->state, &layout,
                                              params->stride, (rsx_be_format)params->format, params->targets);
    if (!handle) return 0;
    for (u32 index = 0; index < VK_ENG_TOPOLOGIES; ++index) {
        if ((mask & (1u << index)) && !vk_eng_variant(&s_epipe[handle - 1], index)) {
            vk_eng_pipeline_release(NULL, handle);
            return 0;
        }
    }
    return handle;
}

static u32 vk_eng_pipeline_create(void* user, const char* vertex, const char* fragment,
                                  const rsx_be_render_state* state, const rsx_vertex_layout_plan* layout,
                                  u32 stride, rsx_be_format format, u32 targets)
{
    if (!s_vk.recipes || !state || !layout)
        return band_vk_create_modules(user, vertex, fragment, state, layout, stride, format, targets);
    const BandVkParameters params = { *state, layout->count, stride, format, targets };
    return band_vk_acquire_pipeline(s_vk.recipes, &params, vertex, fragment, band_vk_build_recipe);
}
