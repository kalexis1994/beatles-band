get_filename_component(BAND_ROOT "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
option(BAND_SONG_BENCHMARK "Enable isolated Quickplay trials in a profiling host" OFF)
set(band_input_target "${BAND_ROOT}/target")
set(band_input_features "")
if(BAND_SONG_BENCHMARK)
    if(NOT BAND_FRAME_PROFILE)
        message(FATAL_ERROR "Quickplay trials require BAND_FRAME_PROFILE")
    endif()
    # Keep test input and tracing out of the normal Cargo archive.
    set(band_input_target "${CMAKE_CURRENT_BINARY_DIR}/benchmark-cargo")
    set(band_input_features --features song-benchmark)
    target_compile_definitions(${PORT_TARGET} PRIVATE BAND_SONG_BENCHMARK=1)
endif()
set(BAND_LIBRARY "${band_input_target}/release/${CMAKE_STATIC_LIBRARY_PREFIX}input_bridge${CMAKE_STATIC_LIBRARY_SUFFIX}")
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
    "${BAND_ROOT}/crates/input-bridge/src/rsx/vulkan_pipelines/*.json"
    "${BAND_ROOT}/crates/instrument-layout/src/*.rs"
    "${BAND_ROOT}/crates/input-prompts/src/*.rs"
    "${BAND_ROOT}/crates/input-prompts/src/*.svg")
add_custom_command(OUTPUT "${BAND_LIBRARY}"
    COMMAND cargo build --locked --release --package input-bridge ${band_input_features} --target-dir "${band_input_target}"
    WORKING_DIRECTORY "${BAND_ROOT}"
    DEPENDS ${BAND_RUST_FILES} "${BAND_ROOT}/Cargo.lock" "${BAND_ROOT}/Cargo.toml"
            "${BAND_ROOT}/crates/microphone-input/Cargo.toml"
            "${BAND_ROOT}/crates/song-library/Cargo.toml"
            "${BAND_ROOT}/crates/ps3-disc/Cargo.toml"
            "${BAND_ROOT}/crates/band-lobby/Cargo.toml"
            "${BAND_ROOT}/crates/instrument-layout/Cargo.toml"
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
if(NOT WIN32)
    target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/stage_trigger.cpp" "${CMAKE_CURRENT_LIST_DIR}/stage_panel.cpp")
    include("${CMAKE_CURRENT_LIST_DIR}/stage_routes.cmake")
endif()
target_sources(${PORT_TARGET} PRIVATE
    "${CMAKE_CURRENT_LIST_DIR}/microphone_abi.cpp"
    "${CMAKE_CURRENT_LIST_DIR}/pad_report.cpp")
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/pad_report.cpp" APPEND PROPERTY INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/input")
