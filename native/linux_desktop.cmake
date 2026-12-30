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
set(boot_library "${BAND_ROOT}/target/release/libboot_check.a")
set(launcher_path "${BAND_ROOT}/target/release/${BAND_LAUNCHER}")
set(boot_inputs "${BAND_ROOT}/Cargo.toml" "${BAND_ROOT}/Cargo.lock"
    "${BAND_ROOT}/crates/game-setup/bles00532.sha256"
    "${BAND_ROOT}/crates/game-setup/blus30282.sha256")
file(GLOB boot_catalogs CONFIGURE_DEPENDS "${BAND_ROOT}/installer/windows/*.wxl")
list(APPEND boot_inputs ${boot_catalogs})
foreach(package IN ITEMS boot-check game-setup ps3-disc startup-image)
    file(GLOB_RECURSE sources CONFIGURE_DEPENDS "${BAND_ROOT}/crates/${package}/src/*.rs")
    list(APPEND boot_inputs ${sources} "${BAND_ROOT}/crates/${package}/Cargo.toml")
endforeach()
add_custom_command(OUTPUT "${boot_library}" "${launcher_path}"
    COMMAND cargo build --locked --release -p boot-check --lib --bin "${BAND_LAUNCHER}"
            --target-dir "${BAND_ROOT}/target"
    WORKING_DIRECTORY "${BAND_ROOT}"
    DEPENDS ${boot_inputs}
    VERBATIM)
add_custom_target(band_boot DEPENDS "${boot_library}" "${launcher_path}")
add_dependencies(${PORT_TARGET} band_boot)
set_source_files_properties("${PS3RECOMP_DIR}/runtime/ppu/ppu_loader.cpp" PROPERTIES HEADER_FILE_ONLY TRUE)
target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/disc_boot.cpp")
target_link_libraries(${PORT_TARGET} PRIVATE "${boot_library}")
add_custom_target(dist
    COMMAND "${CMAKE_COMMAND}" -E make_directory "${BAND_ROOT}/dist"
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different
            "$<TARGET_FILE:${PORT_TARGET}>" "${BAND_ROOT}/dist/TheBeatleBand"
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different
            "${launcher_path}" "$<TARGET_FILE:BandGame>" "${BAND_ROOT}/dist/"
    WORKING_DIRECTORY "${BAND_ROOT}"
    DEPENDS ${PORT_TARGET}
    VERBATIM)

# Packaging is opt-in. A normal build never fetches an AppImage runtime.
set(BAND_APPIMAGE_RUNTIME "" CACHE FILEPATH "Offline x86-64 AppImage runtime")
set(BAND_SDL_NOTICE "/usr/share/doc/libsdl2-2.0-0/copyright" CACHE FILEPATH "SDL2 distribution notice")
add_custom_target(appimage
    COMMAND "${CMAKE_COMMAND}"
            "-DDIST=${BAND_ROOT}/dist"
            "-DSDK_LICENSE=${PS3RECOMP_DIR}/LICENSE"
            "-DSDL_NOTICE=${BAND_SDL_NOTICE}"
            "-DRUNTIME=${BAND_APPIMAGE_RUNTIME}"
            -P "${BAND_ROOT}/installer/linux/package.cmake"
    WORKING_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}"
    DEPENDS dist
    VERBATIM)
