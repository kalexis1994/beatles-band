get_filename_component(BAND_ROOT "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
set(BAND_LIBRARY "${BAND_ROOT}/target/release/${CMAKE_STATIC_LIBRARY_PREFIX}input_bridge${CMAKE_STATIC_LIBRARY_SUFFIX}")
file(GLOB_RECURSE BAND_RUST_FILES CONFIGURE_DEPENDS
    "${BAND_ROOT}/crates/band-lobby/src/*.rs"
    "${BAND_ROOT}/crates/microphone-input/src/*.rs"
    "${BAND_ROOT}/crates/song-library/src/*.rs"
    "${BAND_ROOT}/crates/desktop-updates/src/*.rs"
    "${BAND_ROOT}/crates/desktop-updates/Cargo.toml"
    "${BAND_ROOT}/config/update-public-key.txt"
    "${BAND_ROOT}/crates/ps3-disc/src/*.rs"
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
            "${BAND_ROOT}/crates/microphone-input/Cargo.toml"
            "${BAND_ROOT}/crates/song-library/Cargo.toml"
            "${BAND_ROOT}/crates/ps3-disc/Cargo.toml"
            "${BAND_ROOT}/crates/band-lobby/Cargo.toml"
            "${BAND_ROOT}/crates/input-bridge/Cargo.toml" "${BAND_ROOT}/crates/input-prompts/Cargo.toml"
    VERBATIM)
add_custom_target(band_input DEPENDS "${BAND_LIBRARY}")
add_dependencies(${PORT_TARGET} band_input)
target_link_libraries(${PORT_TARGET} PRIVATE "${BAND_LIBRARY}")
if(WIN32)
    target_link_libraries(${PORT_TARGET} PRIVATE crypt32 secur32 ncrypt)
elseif(CMAKE_SYSTEM_NAME STREQUAL "Linux")
    target_link_libraries(${PORT_TARGET} PRIVATE pulse)
endif()
# Replace only the offline fallback. Explicit NP identities retain priority.
set_property(SOURCE "${PS3RECOMP_DIR}/libs/network/np_psnr.c" TARGET_DIRECTORY ps3recomp_runtime
    APPEND PROPERTY COMPILE_DEFINITIONS np_fake_username=band_local_player_name)
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/register_game_services.cpp" APPEND PROPERTY
    COMPILE_DEFINITIONS BAND_PLAYER_SETUP=1)
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/register_game_services.cpp" APPEND PROPERTY
    INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/filesystem")
target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/pad_connection.cpp")
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/pad_connection.cpp" APPEND PROPERTY
    INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/input")
target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/stage_trigger.cpp")
set_property(SOURCE "${RECOMP_DIR}/ppu_recomp_table.cpp" APPEND PROPERTY COMPILE_DEFINITIONS
    func_0038A9D0=band_draw_panel_directory
    func_001DB1B8=band_draw_options_button
    func_001EBA80=band_queue_label_text
    func_003BD990=band_dispatch_ui_trigger
    func_0095DD30=band_dispatch_prop_anim_message
    func_009661A8=band_dispatch_trans_anim_message)
target_sources(${PORT_TARGET} PRIVATE
    "${CMAKE_CURRENT_LIST_DIR}/microphone_abi.cpp"
    "${CMAKE_CURRENT_LIST_DIR}/stage_panel.cpp"
    "${CMAKE_CURRENT_LIST_DIR}/pad_report.cpp")
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/pad_report.cpp" APPEND PROPERTY INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/input")
