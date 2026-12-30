#pragma once

typedef struct {
    rsx_be_render_state state;
    u32 attributes, stride, format, targets;
} BandVkParameters;
_Static_assert(sizeof(rsx_be_render_state) == 35 * sizeof(u32), "Review Vulkan recipe state");
_Static_assert(offsetof(rsx_be_render_state, alpha_ref_raw) == 2 * sizeof(u32), "Review alpha reference");
_Static_assert(sizeof(BandVkParameters) == 39 * sizeof(u32), "Review Vulkan recipe ABI");
_Static_assert(RSX_BE_FMT_R8G8B8A8 == 3 && RSX_BE_FMT_R16G16B16A16F == 10 &&
               RSX_BE_FMT_R32F == 11 && RSX_BE_FMT_R32G32B32A32F == 12, "Review recipe formats");

typedef u32 (*BandVkBuild)(const BandVkParameters*, const char*, const char*, u32);
static u32 band_vk_build_recipe(const BandVkParameters*, const char*, const char*, u32);
#include "material_program.h"
typedef int (*BandVkTranslate)(_Bool, u32, u32, u32, const u8*, u32, u8*, u32);
extern void* band_vk_open_recipes(BandVkBuild, BandVkTranslate);
extern u32 band_vk_acquire_pipeline(void*, const BandVkParameters*, const char*, const char*, BandVkBuild);
extern void band_vk_record_variant(void*, u32, u32);
extern void band_vk_close_recipes(void*);
