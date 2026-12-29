cmake_minimum_required(VERSION 3.24)
project(BandGame LANGUAGES C CXX RC)
get_filename_component(root "${CMAKE_CURRENT_LIST_DIR}/../.." ABSOLUTE)
set(PS3RECOMP_DIR "${root}/references/ps3recomp")
set(RECOMP_DIR "${root}/build/bles00532/ppu")
set(SPU_DIR "${root}/build/bles00532/spu-fast")
set(PORT_TARGET BandGame)
set(generated "${CMAKE_CURRENT_BINARY_DIR}/guest")
include(imports.cmake)
file(GLOB images CONFIGURE_DEPENDS "${SPU_DIR}/spu_*/spu_recomp.c")
list(LENGTH images image_count)
if(NOT image_count EQUAL 13)
    message(FATAL_ERROR "Expected 13 translated SPU images")
endif()
set(imports "${CMAKE_CURRENT_BINARY_DIR}/engine.lib")
add_custom_command(OUTPUT "${imports}"
    COMMAND lib /nologo /machine:x64 "/def:${CMAKE_CURRENT_SOURCE_DIR}/engine.def" "/out:${imports}"
    DEPENDS engine.def VERBATIM)
include(../startup_tables.cmake)
file(CONFIGURE OUTPUT "${generated}/tables.rc" CONTENT
    "101 RCDATA \"${startup_dir}/BLES00532.startup\"\n102 RCDATA \"${startup_dir}/BLUS30282.startup\"\n" @ONLY)
set_property(SOURCE "${generated}/tables.rc" APPEND PROPERTY OBJECT_DEPENDS
    "${startup_dir}/BLES00532.startup" "${startup_dir}/BLUS30282.startup")
add_library(BandGame SHARED game_api.cpp guest_memory.c "${generated}/tables.rc" ${RECOMP_SOURCES}
    ${images} "${SPU_DIR}/spu_workloads.c" ../stage_panel.cpp ../stage_trigger.cpp
    ../mixer_codec.c "${imports}")
target_link_libraries(BandGame PRIVATE "${imports}")
set_target_properties(BandGame PROPERTIES OUTPUT_NAME "TheBeatleBand.Game" CXX_STANDARD 20 C_STANDARD 17)
target_include_directories(BandGame PRIVATE "${generated}" "${PS3RECOMP_DIR}/include"
    "${PS3RECOMP_DIR}/runtime/ppu" "${PS3RECOMP_DIR}/runtime/spu")
target_compile_options(BandGame PRIVATE "$<$<COMPILE_LANGUAGE:C,CXX>:/w;/bigobj;-fno-strict-aliasing;-fwrapv;-msse4.1>")
set_source_files_properties(${images} "${SPU_DIR}/spu_workloads.c" PROPERTIES COMPILE_DEFINITIONS SPU_USE_DISPATCH_MT)
set_property(SOURCE "${SPU_DIR}/spu_d5256810978f0d42a4a8f7499857098bf37a43d3c62efee2e35941b2c86bf684/spu_recomp.c"
    APPEND PROPERTY COMPILE_DEFINITIONS spu_indirect_branch=band_mixer_branch)
include(../stage_routes.cmake)
include(../regional_instructions.cmake)
include(../microphone_playback.cmake)
include(../render_pacing.cmake)
include(../animation_steps.cmake)
include(../multistream_queue.cmake)
include(../mixer_effects.cmake)
