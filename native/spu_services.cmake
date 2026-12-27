# Only the BLES00532 mixer calls the optional firmware decoder through this ABI.
set(BAND_MIXER "${SPU_DIR}/spu_d5256810978f0d42a4a8f7499857098bf37a43d3c62efee2e35941b2c86bf684/spu_recomp.c")
if(EXISTS "${BAND_MIXER}")
    if(WIN32)
        include("${CMAKE_CURRENT_LIST_DIR}/multistream_queue.cmake")
    endif()
    get_filename_component(BAND_ROOT "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
    set(BAND_SERVICES "${BAND_ROOT}/target/release/${CMAKE_STATIC_LIBRARY_PREFIX}spu_services${CMAKE_STATIC_LIBRARY_SUFFIX}")
    file(GLOB_RECURSE BAND_SERVICES_SOURCE CONFIGURE_DEPENDS "${BAND_ROOT}/crates/spu-services/src/*.rs")
    add_custom_command(OUTPUT "${BAND_SERVICES}"
        COMMAND cargo build --locked --release -p spu-services --target-dir "${BAND_ROOT}/target"
        WORKING_DIRECTORY "${BAND_ROOT}"
        DEPENDS ${BAND_SERVICES_SOURCE} "${BAND_ROOT}/crates/spu-services/Cargo.toml"
                "${BAND_ROOT}/Cargo.toml" "${BAND_ROOT}/Cargo.lock"
        VERBATIM)
    add_custom_target(band_spu_services DEPENDS "${BAND_SERVICES}")
    add_dependencies(${PORT_TARGET} band_spu_services)
    target_link_libraries(${PORT_TARGET} PRIVATE "${BAND_SERVICES}")
    include("${CMAKE_CURRENT_LIST_DIR}/mixer_effects.cmake")
    target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/mixer_codec.c")
    set_property(SOURCE "${BAND_MIXER}" APPEND PROPERTY COMPILE_DEFINITIONS
        spu_indirect_branch=band_mixer_branch)
    target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/spurs_queue.c")
    include("${CMAKE_CURRENT_LIST_DIR}/event_flags.cmake")
    set_property(SOURCE "${spurs_source}" TARGET_DIRECTORY ps3recomp_runtime
        APPEND PROPERTY COMPILE_DEFINITIONS
            _cellSpursSendSignal=sdk_spurs_send_signal
            cellSpursQueuePushBody=sdk_queue_push
            cellSpursQueuePopBody=sdk_queue_pop)
    set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/spurs_queue.c" APPEND PROPERTY
        INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/spurs")
endif()
