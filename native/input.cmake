get_filename_component(BAND_ROOT "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
set(BAND_LIBRARY "${BAND_ROOT}/target/release/input_bridge.lib")
file(GLOB_RECURSE BAND_RUST_FILES CONFIGURE_DEPENDS
    "${BAND_ROOT}/crates/input-bridge/src/*.rs"
    "${BAND_ROOT}/crates/input-bridge/src/*.hlsl"
    "${BAND_ROOT}/crates/input-prompts/src/*.rs")
add_custom_command(OUTPUT "${BAND_LIBRARY}"
    COMMAND cargo build --locked --release --package input-bridge --target-dir "${BAND_ROOT}/target"
    WORKING_DIRECTORY "${BAND_ROOT}"
    DEPENDS ${BAND_RUST_FILES} "${BAND_ROOT}/Cargo.lock" "${BAND_ROOT}/Cargo.toml"
            "${BAND_ROOT}/crates/input-bridge/Cargo.toml" "${BAND_ROOT}/crates/input-prompts/Cargo.toml"
    VERBATIM)
add_custom_target(band_input DEPENDS "${BAND_LIBRARY}")
add_dependencies(${PORT_TARGET} band_input)
target_link_libraries(${PORT_TARGET} PRIVATE "${BAND_LIBRARY}" comctl32 userenv ws2_32 bcrypt ntdll)
target_sources(${PORT_TARGET} PRIVATE
    "${CMAKE_CURRENT_LIST_DIR}/desktop_controls.cpp"
    "${CMAKE_CURRENT_LIST_DIR}/control_art.cpp"
    "${CMAKE_CURRENT_LIST_DIR}/pad_report.cpp")
set_property(SOURCE "${PS3RECOMP_DIR}/libs/input/cellPad.c" TARGET_DIRECTORY ps3recomp_runtime
    APPEND PROPERTY COMPILE_DEFINITIONS cellPadGetData=sdk_pad_get_data
                                        cellPadPeriphGetInfo=sdk_pad_peripheral_info)
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/pad_report.cpp" APPEND PROPERTY INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/input")
target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/prompt_pipeline.cpp" "${CMAKE_CURRENT_LIST_DIR}/menu_draw.cpp")
# Keep PS3Recomp unchanged. Only the live renderer uses the game's controller font.
set_property(SOURCE "${PS3RECOMP_DIR}/libs/video/rsx_live_draw.c" TARGET_DIRECTORY ps3recomp_runtime
    APPEND PROPERTY COMPILE_DEFINITIONS
        rsx_dispatch_init=band_init_menu_draw
        rsx_dsp_get_texture=band_read_binding
        rsx_fp_structural_hash=band_fragment_key
        rsx_fp_decompile_buffered_ex=band_translate_fragment)
