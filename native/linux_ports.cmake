# The shared lobby polls desktop input on port zero. Reserve it on both
# initial SDL discovery and reconnection, leaving physical pads on 1..3.
set(pad_source "${PS3RECOMP_DIR}/libs/input/cellPad.c")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${pad_source}")
file(READ "${pad_source}" pad_code)
set(port_loop "for (int p = 0; p < PAD_MAX_HOST_PORTS && port < 0; p++)")
string(REPLACE "${port_loop}" "for (int p = 1; p < PAD_MAX_HOST_PORTS && port < 0; p++)"
    routed_code "${pad_code}")
string(REGEX MATCHALL "PAD_MAX_HOST_PORTS && port < 0" loops "${pad_code}")
list(LENGTH loops loop_count)
if(NOT loop_count EQUAL 2 OR routed_code STREQUAL pad_code OR routed_code MATCHES "p = 0; p < PAD_MAX_HOST_PORTS && port < 0")
    message(FATAL_ERROR "Review the SDK's SDL controller allocation loops")
endif()
set(pad_adapter "${CMAKE_CURRENT_BINARY_DIR}/band_sdl_ports.c")
file(GENERATE OUTPUT "${pad_adapter}" CONTENT "${routed_code}")
set_property(SOURCE "${pad_source}" TARGET_DIRECTORY ps3recomp_runtime PROPERTY HEADER_FILE_ONLY ON)
target_sources(ps3recomp_runtime PRIVATE "${pad_adapter}")
set_source_files_properties("${pad_adapter}" TARGET_DIRECTORY ps3recomp_runtime PROPERTIES
    INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/input"
    COMPILE_DEFINITIONS "cellPadPeriphGetInfo=sdk_pad_peripheral_info;cellPadGetData=sdk_pad_get_data")
