set(depth_shader "${CMAKE_CURRENT_BINARY_DIR}/packed_depth_spirv.h")
set(depth_source "${CMAKE_CURRENT_LIST_DIR}/pack_depth.comp")
add_custom_command(OUTPUT "${depth_shader}"
    COMMAND "${BAND_GLSLANG}" -V --target-env vulkan1.0 --vn band_depth_spirv
            -o "${depth_shader}" "${depth_source}"
    DEPENDS "${depth_source}" VERBATIM)
add_custom_target(band_depth_shader DEPENDS "${depth_shader}")
add_dependencies(ps3recomp_runtime band_depth_shader)

band_vk_replace("    vk_buffer tile_capture;" [=[
    VkDescriptorSetLayout depth_bindings;
    VkPipelineLayout depth_layout;
    VkPipeline depth_pipeline;
    vk_buffer tile_capture;]=])
band_vk_replace("    band_vk_panel_destroy();\n        vk_guest_shutdown();"
    "    band_vk_panel_destroy();\n        band_vk_depth_destroy();\n        vk_guest_shutdown();")
band_vk_replace("    u8       kind;" [=[    u8       kind;
    VkImageView depth_view;
    u32 packed_color, packed_source;]=])
band_vk_replace("    if (s_eobj[handle].kind == VK_ENG_COLOR)\n        for" [=[
    if (s_eobj[handle].depth_view) {
        if (s_eb_pending) vk_eng_flush();
        pvkDestroyImageView(s_vk.device, s_eobj[handle].depth_view, NULL);
    }
    if (s_eobj[handle].packed_source) {
        vk_eng_obj *owner = vk_eng_get(s_eobj[handle].packed_source, VK_ENG_DEPTH);
        if (owner && owner->packed_color == handle) owner->packed_color = 0;
    }
    if (s_eobj[handle].kind == VK_ENG_COLOR)
        for]=])
band_vk_replace("o->kind == VK_ENG_COLOR && !o->snapshot, depth ="
    "o->kind == VK_ENG_COLOR && !o->snapshot && !o->packed_source, depth =")

# Sample only formats supporting the combined depth and sampling usages.
band_vk_replace("X(vkGetPhysicalDeviceFormatProperties)"
    "X(vkGetPhysicalDeviceFormatProperties) X(vkGetPhysicalDeviceImageFormatProperties)")
band_vk_replace("static u32 vk_eng_depth_target_create(void* user, u32 w, u32 h)"
    "#include \"vulkan_depth_pipeline.h\"\nstatic u32 vk_eng_depth_target_create(void* user, u32 w, u32 h)")
band_vk_replace([=[    if (vk_create_image(&o->im, s_vk.depth_format, w, h,
                        VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT |
                        VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT,
                        s_vk.depth_aspect)) {]=] [=[
    if (band_vk_create_depth(o, w, h)) {]=])

# Transient sets retire with the graphics batch. No descriptor is changed
# while an earlier dispatch could still be reading it.
band_vk_replace("    VkDescriptorPoolSize ps[3] = {\n        { VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER, 2 * VK_EB_MAX_SETS },"
    "    VkDescriptorPoolSize ps[4] = {\n        { VK_DESCRIPTOR_TYPE_STORAGE_IMAGE, VK_EB_MAX_SETS },\n        { VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER, 2 * VK_EB_MAX_SETS },")
band_vk_replace(".maxSets = VK_EB_MAX_SETS, .poolSizeCount = 3" ".maxSets = VK_EB_MAX_SETS, .poolSizeCount = 4")
band_vk_replace("static const rsx_draw_backend s_vk_engine_backend = {"
    "#include \"vulkan_depth_dispatch.h\"\nstatic const rsx_draw_backend s_vk_engine_backend = {\n    .depth_as_color = band_vk_depth_as_color,")
