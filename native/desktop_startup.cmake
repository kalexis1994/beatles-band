get_filename_component(BAND_ROOT "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
set(BAND_STARTUP "${BAND_ROOT}/target/release/boot_check.lib")
add_custom_command(OUTPUT "${BAND_STARTUP}"
    COMMAND cargo build --locked --release --lib -p boot-check --target-dir "${BAND_ROOT}/target"
    WORKING_DIRECTORY "${BAND_ROOT}"
    DEPENDS "${BAND_ROOT}/Cargo.toml" "${BAND_ROOT}/Cargo.lock"
            "${BAND_ROOT}/crates/boot-check/Cargo.toml"
            "${BAND_ROOT}/crates/boot-check/src/lib.rs"
            "${BAND_ROOT}/crates/boot-check/src/game_layout.rs"
            "${BAND_ROOT}/crates/boot-check/src/user_data.rs"
            "${BAND_ROOT}/crates/boot-check/src/legacy_import.rs"
            "${BAND_ROOT}/crates/boot-check/src/windows_startup.rs"
    VERBATIM)
add_custom_target(band_startup DEPENDS "${BAND_STARTUP}")
add_dependencies(${PORT_TARGET} band_startup)
target_link_libraries(${PORT_TARGET} PRIVATE "${BAND_STARTUP}")
target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/desktop_startup.cpp")
set_property(SOURCE "${CMAKE_CURRENT_SOURCE_DIR}/main.cpp" APPEND PROPERTY
    COMPILE_DEFINITIONS main=band_run_game)
set_target_properties(${PORT_TARGET} PROPERTIES WIN32_EXECUTABLE TRUE)
target_link_options(${PORT_TARGET} PRIVATE /ENTRY:mainCRTStartup)

add_custom_target(dist
    COMMAND "${CMAKE_COMMAND}" -E make_directory "${BAND_ROOT}/dist"
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different "$<TARGET_FILE:${PORT_TARGET}>"
            "${BAND_ROOT}/dist/TheBeatleBand.exe"
    DEPENDS ${PORT_TARGET}
    VERBATIM)
