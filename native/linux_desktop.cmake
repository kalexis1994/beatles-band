include("${CMAKE_CURRENT_LIST_DIR}/linux_ports.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_backend.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_draw_engine.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/gcm_color_copy.cmake")

# Keep the guest video mode and Vulkan render target in sync.
target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/vulkan_display.c")
include("${CMAKE_CURRENT_LIST_DIR}/linux_frame_clock.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/render_pacing.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/animation_steps.cmake")

get_filename_component(BAND_ROOT "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
set(BAND_LAUNCHER "the-beatle-band-launcher")
add_custom_target(dist
    COMMAND cargo build --locked --release -p boot-check --bin "${BAND_LAUNCHER}"
            --target-dir "${BAND_ROOT}/target"
    COMMAND "${CMAKE_COMMAND}" -E make_directory "${BAND_ROOT}/dist"
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different
            "$<TARGET_FILE:${PORT_TARGET}>" "${BAND_ROOT}/dist/TheBeatleBand"
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different
            "${BAND_ROOT}/target/release/${BAND_LAUNCHER}" "${BAND_ROOT}/dist/${BAND_LAUNCHER}"
    WORKING_DIRECTORY "${BAND_ROOT}"
    DEPENDS ${PORT_TARGET}
    VERBATIM)
