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
band_vk_replace("int rsx_vulkan_backend_pump_messages(void)\n{"
    "#include \"setup_sdl.h\"\nint rsx_vulkan_backend_pump_messages(void)\n{")
band_vk_replace("    while (SDL_PollEvent(&e)) {" [=[    const int setup = band_setup_input();
    while (SDL_PollEvent(&e)) {
        if (setup && band_setup_event(&e, s_vk.window)) continue;]=])
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_passes.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_sampling.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_submission.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_transfers.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_depth.cmake")

set(vk_adapter "${CMAKE_CURRENT_BINARY_DIR}/band_vulkan.c")
file(GENERATE OUTPUT "${vk_adapter}" CONTENT "${vk_code}")
set_property(SOURCE "${vk_source}" TARGET_DIRECTORY ps3recomp_runtime PROPERTY HEADER_FILE_ONLY ON)
add_custom_target(band_panel_shader DEPENDS "${panel_shader}")
add_dependencies(ps3recomp_runtime band_panel_shader)
target_sources(ps3recomp_runtime PRIVATE "${vk_adapter}")
set_source_files_properties("${vk_adapter}" TARGET_DIRECTORY ps3recomp_runtime PROPERTIES
    INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/video;${CMAKE_CURRENT_LIST_DIR};${CMAKE_CURRENT_BINARY_DIR}")
