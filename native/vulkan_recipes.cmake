# Reserve space for unclaimed preparations without reducing the guest's
# pipeline budget. All slots still follow normal Vulkan engine teardown.
band_vk_replace("#define VK_ENG_MAX_PIPE   8192" "#define VK_ENG_MAX_PIPE   (8192 + 1024)")
band_vk_replace("    double present_slot_seconds;" [=[    double present_slot_seconds;
    void* recipes;]=])
band_vk_replace("static void vk_pt_start(void);" [=[#include "vulkan_recipes.h"
static void vk_pt_start(void);]=])
band_vk_replace("    if (rsx_present_thread_requested()) vk_pt_start();" [=[    if (s_g.on) s_vk.recipes = band_vk_open_recipes(band_vk_build_recipe, band_decompile_material);
    if (rsx_present_thread_requested()) vk_pt_start();]=])
band_vk_replace("static u32 vk_eng_pipeline_create(void* user," "static u32 band_vk_create_modules(void* user,")
band_vk_replace("    return P->variant[topo_idx];" [=[    if (s_vk.recipes)
        band_vk_record_variant(s_vk.recipes, (u32)(P - s_epipe) + 1u, topo_idx);
    return P->variant[topo_idx];]=])
band_vk_replace("static void vk_eng2_shutdown(void* user)\n{" [=[#include "vulkan_recipe_adapter.h"
static void vk_eng2_shutdown(void* user)
{
    band_vk_close_recipes(s_vk.recipes);
    s_vk.recipes = NULL;]=])
