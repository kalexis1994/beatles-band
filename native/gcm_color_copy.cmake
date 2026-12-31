# Intercept eligible local copies before the SDK materializes guest rows.
set(gcm_source "${PS3RECOMP_DIR}/libs/video/cellGcmSys.c")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${gcm_source}")
file(READ "${gcm_source}" gcm_code)
function(band_gcm_insert before insertion)
    string(FIND "${gcm_code}" "${before}" first)
    string(FIND "${gcm_code}" "${before}" last REVERSE)
    if(first EQUAL -1 OR NOT first EQUAL last)
        message(FATAL_ERROR "Review GCM transfer site: ${before}")
    endif()
    string(REPLACE "${before}" "${insertion}\n${before}" result "${gcm_code}")
    set(gcm_code "${result}" PARENT_SCOPE)
endfunction()
band_gcm_insert("static void nv3089_blit(void)" "#include \"gcm_color_copy.h\"")
band_gcm_insert("    if (bpp == 4) nv3089_engine_read(in_pitch, out_w, out_h);"
    "    if (bpp == 4 && band_copy_local_color(in_pitch, dst_pitch)) return;")

include("${CMAKE_CURRENT_LIST_DIR}/gcm_draw_packets.cmake")
set(gcm_adapter "${CMAKE_CURRENT_BINARY_DIR}/band_gcm.c")
file(GENERATE OUTPUT "${gcm_adapter}" CONTENT "${gcm_code}")
set_property(SOURCE "${gcm_source}" TARGET_DIRECTORY ps3recomp_runtime PROPERTY HEADER_FILE_ONLY ON)
target_sources(ps3recomp_runtime PRIVATE "${gcm_adapter}")
set_source_files_properties("${gcm_adapter}" TARGET_DIRECTORY ps3recomp_runtime PROPERTIES
    INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/video;${CMAKE_CURRENT_LIST_DIR}")
