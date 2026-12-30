# Keep one VM, scheduler and Rust runtime in the host. The translated code
# resolves those services from the executable through the ELF dynamic linker.
set(root "${BAND_ROOT}")
if(BAND_DISC_ID)
    message(FATAL_ERROR "The Linux module requires both supported disc editions")
endif()
include("${CMAKE_CURRENT_LIST_DIR}/../startup_tables.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/../multistream_queue.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/hybrid.cmake")
file(SIZE "${startup_dir}/BLES00532.startup" eu_size)
file(SIZE "${startup_dir}/BLUS30282.startup" us_size)
set(tables "${CMAKE_CURRENT_BINARY_DIR}/linux_tables.cpp")
configure_file("${CMAKE_CURRENT_LIST_DIR}/linux_tables.cpp.in" "${tables}" @ONLY)
set_property(SOURCE "${tables}" APPEND PROPERTY OBJECT_DEPENDS ${startup_inputs})

# Move the replacement units together with the originals they supersede.
# Source properties (including HEADER_FILE_ONLY) belong to this directory.
get_target_property(host_sources ${PORT_TARGET} SOURCES)
set(guest_sources ${RECOMP_SOURCES} ${SPU_LIFTED} "${SPU_DIR}/spu_workloads.c"
    "${mic_unit}" "${paced_unit}" "${CMAKE_CURRENT_BINARY_DIR}/band_regional_instructions.cpp")
foreach(source IN LISTS host_sources)
    if(source MATCHES "/band_animation_[0-9]+[.]cpp$")
        list(APPEND guest_sources "${source}")
    endif()
endforeach()
list(REMOVE_ITEM host_sources ${guest_sources})
set_property(TARGET ${PORT_TARGET} PROPERTY SOURCES "${host_sources}")
add_library(BandGame SHARED ${guest_sources} "${tables}")
set_target_properties(BandGame PROPERTIES OUTPUT_NAME "TheBeatleBand.Game" CXX_STANDARD 20 C_STANDARD 17)
target_include_directories(BandGame PRIVATE "$<TARGET_PROPERTY:${PORT_TARGET},INCLUDE_DIRECTORIES>")
target_compile_definitions(BandGame PRIVATE "$<TARGET_PROPERTY:${PORT_TARGET},COMPILE_DEFINITIONS>")
# The lifted SPU sources inline the SDK's SIMD helpers. Inherit the
# runtime's probed ISA flags without linking a second runtime into the module.
target_compile_options(BandGame PRIVATE -fno-strict-aliasing -fwrapv
    "$<$<COMPILE_LANGUAGE:C>:$<TARGET_PROPERTY:ps3recomp_runtime,INTERFACE_COMPILE_OPTIONS>>")
set_target_properties(${PORT_TARGET} PROPERTIES ENABLE_EXPORTS ON
    BUILD_WITH_INSTALL_RPATH ON INSTALL_RPATH "$ORIGIN")
target_link_libraries(${PORT_TARGET} PRIVATE BandGame)
if(CMAKE_SYSTEM_PROCESSOR MATCHES "^(x86_64|AMD64)$" AND CMAKE_C_COMPILER_ID MATCHES "Clang|GNU")
    include("${CMAKE_CURRENT_LIST_DIR}/linux_mixer.cmake")
    band_add_avx512_mixer()
endif()
