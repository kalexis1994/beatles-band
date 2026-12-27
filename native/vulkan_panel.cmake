# Compose the Rust panel into the fresh display image. The guest surface
# stays untouched, even if a host presentation repeats the same scene.
find_program(BAND_GLSLANG glslangValidator REQUIRED)
set(panel_shader "${CMAKE_CURRENT_BINARY_DIR}/selector_spirv.h")
set(panel_source "${CMAKE_CURRENT_LIST_DIR}/selector_blend.comp")
add_custom_command(OUTPUT "${panel_shader}"
    COMMAND "${BAND_GLSLANG}" -V --target-env vulkan1.0 --vn band_selector_spirv
            -o "${panel_shader}" "${panel_source}"
    DEPENDS "${panel_source}" VERBATIM)

set(vk_source "${PS3RECOMP_DIR}/libs/video/rsx_vulkan_backend.c")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${vk_source}")
file(READ "${vk_source}" vk_code)
function(band_vk_replace before after)
    string(FIND "${vk_code}" "${before}" first)
    string(FIND "${vk_code}" "${before}" last REVERSE)
    if(first EQUAL -1 OR NOT first EQUAL last)
        message(FATAL_ERROR "Review Vulkan adapter site: ${before}")
    endif()
    string(REPLACE "${before}" "${after}" result "${vk_code}")
    set(vk_code "${result}" PARENT_SCOPE)
endfunction()

band_vk_replace("#define VK_PRESENT_SLOTS 3" "#define VK_PRESENT_SLOTS 3\n#include \"vulkan_panel_resources.h\"")
band_vk_replace("X(vkCreateGraphicsPipelines)" "X(vkCreateGraphicsPipelines) X(vkCreateComputePipelines) X(vkCmdDispatch)")
band_vk_replace("!(props[i].queueFlags & VK_QUEUE_GRAPHICS_BIT)"
    "!(props[i].queueFlags & VK_QUEUE_GRAPHICS_BIT) || !(props[i].queueFlags & VK_QUEUE_COMPUTE_BIT)")
band_vk_replace("vk_create_image(&s_vk.color, VK_FORMAT_R8G8B8A8_UNORM, s_vk.width, s_vk.height,"
    "vk_create_image(&s_vk.color, VK_FORMAT_R8G8B8A8_UNORM, s_vk.width, s_vk.height, VK_IMAGE_USAGE_STORAGE_BIT |")
band_vk_replace("static void vk_eng_present(void* user, u32 surface)"
    "#include \"vulkan_panel.h\"\nstatic void vk_eng_present(void* user, u32 surface)")
band_vk_replace("        vk_present_record_end(cb);\n    }\n    pthread_mutex_unlock(&s_vk.present_mu);\n    s_g.last_draws"
    "        if (o) band_vk_panel_draw(cb, s_vk.present_slot);\n        vk_present_record_end(cb);\n    }\n    pthread_mutex_unlock(&s_vk.present_mu);\n    s_g.last_draws")
band_vk_replace("if (vk_create_pipeline_objects()) return -1;"
    "if (vk_create_pipeline_objects() || band_vk_panel_init()) return -1;")
band_vk_replace("        vk_device_idle();\n        vk_guest_shutdown();"
    "        vk_device_idle();\n        band_vk_panel_destroy();\n        vk_guest_shutdown();")

set(vk_adapter "${CMAKE_CURRENT_BINARY_DIR}/band_vulkan.c")
file(GENERATE OUTPUT "${vk_adapter}" CONTENT "${vk_code}")
set_property(SOURCE "${vk_source}" TARGET_DIRECTORY ps3recomp_runtime PROPERTY HEADER_FILE_ONLY ON)
add_custom_target(band_panel_shader DEPENDS "${panel_shader}")
add_dependencies(ps3recomp_runtime band_panel_shader)
target_sources(ps3recomp_runtime PRIVATE "${vk_adapter}")
set_source_files_properties("${vk_adapter}" TARGET_DIRECTORY ps3recomp_runtime PROPERTIES
    INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/video;${CMAKE_CURRENT_LIST_DIR};${CMAKE_CURRENT_BINARY_DIR}")
