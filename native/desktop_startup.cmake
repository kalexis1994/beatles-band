target_include_directories(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/game_module")
get_filename_component(BAND_ROOT "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
set(boot_target "${BAND_ROOT}/target")
if(NOT "$ENV{BAND_PACKAGED_MODULE_SHA256}" STREQUAL "")
    # Keep a module-pinned launcher out of ordinary developer builds.
    set(boot_target "${CMAKE_CURRENT_BINARY_DIR}/boot-target")
endif()
set(BAND_STARTUP "${boot_target}/release/boot_check.lib")
target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/game_module/engine.def"
    "${CMAKE_CURRENT_LIST_DIR}/game_module/transfer_slots.c"
    "${PS3RECOMP_DIR}/runtime/spu/spu_dispatch_mt.c")
set_property(SOURCE "${PS3RECOMP_DIR}/runtime/spu/spu_dispatch_mt.c" APPEND PROPERTY COMPILE_DEFINITIONS SPU_USE_DISPATCH_MT)
set_target_properties(${PORT_TARGET} PROPERTIES OUTPUT_NAME "The Beatles Rock Band" ENABLE_EXPORTS TRUE)
set_source_files_properties("${PS3RECOMP_DIR}/runtime/ppu/ppu_loader.cpp" PROPERTIES HEADER_FILE_ONLY TRUE)
target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/disc_boot.cpp")
add_custom_command(OUTPUT "${BAND_STARTUP}"
    COMMAND "${CMAKE_COMMAND}" -E env "BAND_PACKAGED_MODULE_SHA256=$ENV{BAND_PACKAGED_MODULE_SHA256}"
            cargo build --locked --release --lib -p boot-check --target-dir "${boot_target}"
    WORKING_DIRECTORY "${BAND_ROOT}"
    DEPENDS "${BAND_ROOT}/Cargo.toml" "${BAND_ROOT}/Cargo.lock"
            "${BAND_ROOT}/crates/startup-image/src/module.rs"
            "${BAND_ROOT}/crates/startup-image/src/lib.rs" "${BAND_ROOT}/crates/ps3-disc/src/lib.rs"
            "${BAND_ROOT}/crates/boot-check/src/disc_boot.rs"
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
    COMPILE_DEFINITIONS main=band_run_game ppu_load_elf=band_load_program)
set_target_properties(${PORT_TARGET} PROPERTIES WIN32_EXECUTABLE TRUE)
target_link_options(${PORT_TARGET} PRIVATE /ENTRY:mainCRTStartup)

add_custom_target(dist
    COMMAND "${CMAKE_COMMAND}" -E make_directory "${BAND_ROOT}/dist"
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different "$<TARGET_FILE:${PORT_TARGET}>"
            "${BAND_ROOT}/dist/$<TARGET_FILE_NAME:${PORT_TARGET}>"
    DEPENDS ${PORT_TARGET}
    VERBATIM)
