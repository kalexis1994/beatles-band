include("${CMAKE_CURRENT_LIST_DIR}/linux_ports.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_backend.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_draw_engine.cmake")

# Keep the guest video mode and Vulkan render target in sync.
target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/vulkan_display.c")
set_property(SOURCE "${CMAKE_CURRENT_SOURCE_DIR}/main.cpp" APPEND PROPERTY
    COMPILE_DEFINITIONS rsx_vulkan_backend_init=band_initialize_vulkan_display)

get_filename_component(BAND_ROOT "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
set(BAND_LAUNCHER "beatles-band-launcher")
add_custom_target(dist
    COMMAND cargo build --locked --release -p boot-check --bin "${BAND_LAUNCHER}"
            --target-dir "${BAND_ROOT}/target"
    COMMAND "${CMAKE_COMMAND}" -E make_directory "${BAND_ROOT}/dist"
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different
            "$<TARGET_FILE:${PORT_TARGET}>" "${BAND_ROOT}/dist/BeatlesBand"
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different
            "${BAND_ROOT}/target/release/${BAND_LAUNCHER}" "${BAND_ROOT}/dist/${BAND_LAUNCHER}"
    WORKING_DIRECTORY "${BAND_ROOT}"
    DEPENDS ${PORT_TARGET}
    VERBATIM)
