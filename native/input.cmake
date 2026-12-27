get_filename_component(BAND_ROOT "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
set(BAND_LIBRARY "${BAND_ROOT}/target/release/input_bridge.lib")
file(GLOB_RECURSE BAND_RUST_FILES CONFIGURE_DEPENDS
    "${BAND_ROOT}/crates/band-lobby/src/*.rs"
    "${BAND_ROOT}/crates/band-lobby/README.md"
    "${BAND_ROOT}/crates/input-bridge/src/*.rs"
    "${BAND_ROOT}/crates/input-bridge/src/*.svg"
    "${BAND_ROOT}/crates/input-bridge/src/*.hlsl"
    "${BAND_ROOT}/crates/input-prompts/src/*.rs"
    "${BAND_ROOT}/crates/input-prompts/src/*.svg")
add_custom_command(OUTPUT "${BAND_LIBRARY}"
    COMMAND cargo build --locked --release --package input-bridge --target-dir "${BAND_ROOT}/target"
    WORKING_DIRECTORY "${BAND_ROOT}"
    DEPENDS ${BAND_RUST_FILES} "${BAND_ROOT}/Cargo.lock" "${BAND_ROOT}/Cargo.toml"
            "${BAND_ROOT}/crates/band-lobby/Cargo.toml"
            "${BAND_ROOT}/crates/input-bridge/Cargo.toml" "${BAND_ROOT}/crates/input-prompts/Cargo.toml"
    VERBATIM)
add_custom_target(band_input DEPENDS "${BAND_LIBRARY}")
add_dependencies(${PORT_TARGET} band_input)
target_link_libraries(${PORT_TARGET} PRIVATE "${BAND_LIBRARY}" comctl32 userenv ws2_32 bcrypt ntdll
    user32 gdi32 winmm imm32 ole32 oleaut32 version uuid advapi32 setupapi shell32 dinput8)
target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/stage_trigger.cpp")
set_property(SOURCE "${RECOMP_DIR}/ppu_recomp_table.cpp" APPEND PROPERTY COMPILE_DEFINITIONS
    func_0038A9D0=band_draw_panel_directory
    func_001DB1B8=band_draw_options_button
    func_001EBA80=band_queue_label_text
    func_003BD990=band_dispatch_ui_trigger
    func_0095DD30=band_dispatch_prop_anim_message
    func_009661A8=band_dispatch_trans_anim_message)
target_sources(${PORT_TARGET} PRIVATE
    "${CMAKE_CURRENT_LIST_DIR}/stage_panel.cpp"
    "${CMAKE_CURRENT_LIST_DIR}/panel_blend.cpp"
    "${CMAKE_CURRENT_LIST_DIR}/desktop_controls.cpp"
    "${CMAKE_CURRENT_LIST_DIR}/control_art.cpp"
    "${CMAKE_CURRENT_LIST_DIR}/pad_report.cpp")
# Compile the SDK pad implementation once, inside the XInput ABI adapter.
set_property(SOURCE "${PS3RECOMP_DIR}/libs/input/cellPad.c" TARGET_DIRECTORY ps3recomp_runtime
    PROPERTY HEADER_FILE_ONLY ON)
target_sources(ps3recomp_runtime PRIVATE "${CMAKE_CURRENT_LIST_DIR}/desktop_ports.c")
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/desktop_ports.c" TARGET_DIRECTORY ps3recomp_runtime
    APPEND PROPERTY INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/input")
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/pad_report.cpp" APPEND PROPERTY INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/input")
target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/fragment_pipeline.cpp" "${CMAKE_CURRENT_LIST_DIR}/menu_draw.cpp")
# Apply port adaptations to the live renderer only.
include("${CMAKE_CURRENT_LIST_DIR}/live_renderer.cmake")
set_property(SOURCE "${PS3RECOMP_DIR}/libs/video/rsx_live_draw.c" TARGET_DIRECTORY ps3recomp_runtime
    PROPERTY HEADER_FILE_ONLY ON)
target_sources(ps3recomp_runtime PRIVATE "${CMAKE_CURRENT_LIST_DIR}/live_scene.c")
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/live_scene.c" TARGET_DIRECTORY ps3recomp_runtime
    APPEND PROPERTY INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/video" "${CMAKE_CURRENT_BINARY_DIR}")
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/live_scene.c" TARGET_DIRECTORY ps3recomp_runtime
    APPEND PROPERTY COMPILE_DEFINITIONS
        rsx_dispatch_init=band_init_menu_draw
        rsx_dsp_get_texture=band_read_binding
        rsx_fp_structural_hash=band_fragment_key
        rsx_fp_decompile_buffered_ex=band_translate_fragment)
