# Compose the device, pass and panel adapters in one private SDK translation unit.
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

include("${CMAKE_CURRENT_LIST_DIR}/vulkan_panel.cmake")
band_vk_replace("#define VK_GLOBAL_FNS(X) X(vkCreateInstance)"
    "#define VK_GLOBAL_FNS(X) X(vkCreateInstance) X(vkEnumerateInstanceExtensionProperties)")
band_vk_replace("static int vk_load_instance_functions(void)"
    "#include \"vulkan_surface_extensions.h\"\nstatic int vk_load_instance_functions(void)")
band_vk_replace("    VkResult ir = pvkCreateInstance(&ci, NULL, &s_vk.instance);"
    "    VkResult ir = band_vk_create_instance(&ci, &s_vk.instance);")
band_vk_replace("int rsx_vulkan_backend_pump_messages(void)\n{"
    "#include \"setup_sdl.h\"\nint rsx_vulkan_backend_pump_messages(void)\n{")
band_vk_replace("    while (SDL_PollEvent(&e)) {" [=[    const int setup = band_setup_input();
    while (SDL_PollEvent(&e)) {
        if (band_pointer_input(&e, s_vk.window)) continue;
        if (setup && band_setup_event(&e, s_vk.window)) continue;]=])
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_passes.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_draw_state.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_sampling.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_submission.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_work.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_recipes.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_transfers.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_depth.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_material.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_resident_meshes.cmake")

# All SDK lifetime boundaries, including depth views, must see a submitted
# graphics slot even when the next command buffer has no recorded draws.
# vk_begin has a separate checked flush for the active recording only.
string(REGEX MATCHALL "if \\(s_eb_pending\\) vk_eng_flush\\(\\)" lifetime_checks "${vk_code}")
list(LENGTH lifetime_checks lifetime_count)
if(NOT lifetime_count EQUAL 9)
    message(FATAL_ERROR "Review Vulkan graphics batch lifetime boundaries")
endif()
string(REPLACE "if (s_eb_pending) vk_eng_flush();"
    "if (s_eb_pending || s_vk.spare_busy) vk_eng_flush();" vk_code "${vk_code}")

set(vk_adapter "${CMAKE_CURRENT_BINARY_DIR}/band_vulkan.c")
file(GENERATE OUTPUT "${vk_adapter}" CONTENT "${vk_code}")
set_property(SOURCE "${vk_source}" TARGET_DIRECTORY ps3recomp_runtime PROPERTY HEADER_FILE_ONLY ON)
add_custom_target(band_panel_shader DEPENDS "${panel_shader}")
add_dependencies(ps3recomp_runtime band_panel_shader)
target_sources(ps3recomp_runtime PRIVATE "${vk_adapter}")
set_source_files_properties("${vk_adapter}" TARGET_DIRECTORY ps3recomp_runtime PROPERTIES
    INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/video;${CMAKE_CURRENT_LIST_DIR};${CMAKE_CURRENT_BINARY_DIR}")
