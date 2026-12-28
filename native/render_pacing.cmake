# BLES00532: Rnd's end-of-frame wait reads the requested blank count twice
# (alternate branches). Use the original zero-interval path for free rendering.
# The interrupt handler, counter reset, command fences and buffer swap are intact.
set(render_unit "${RECOMP_DIR}/ppu_recomp_030.cpp")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${render_unit}")
file(READ "${render_unit}" render_code)
string(FIND "${render_code}" "void func_004E99E8(ppu_context* ctx) {" begin_wait)
string(FIND "${render_code}" "void func_004E9B28(ppu_context* ctx) {" end_wait)
if(begin_wait LESS 0 OR end_wait LESS_EQUAL begin_wait)
    message(FATAL_ERROR "Review the BLES00532 renderer wait boundary")
endif()
math(EXPR wait_length "${end_wait} - ${begin_wait}")
string(SUBSTRING "${render_code}" ${begin_wait} ${wait_length} wait_code)
set(load_interval "ctx->gpr[9] = vm_read32(ctx->gpr[3] + 0xDC);")
string(FIND "${wait_code}" "${load_interval}" first_read)
string(FIND "${wait_code}" "${load_interval}" last_read REVERSE)
math(EXPR middle_start "${first_read} + 1")
math(EXPR middle_length "${last_read} - ${middle_start}")
if(first_read LESS 0 OR last_read LESS_EQUAL first_read)
    message(FATAL_ERROR "Review the BLES00532 vertical blank interval reads")
endif()
string(SUBSTRING "${wait_code}" ${middle_start} ${middle_length} between_reads)
string(FIND "${between_reads}" "${load_interval}" extra_read)
if(NOT extra_read EQUAL -1 OR NOT wait_code MATCHES "goto loc_004E9B18")
    message(FATAL_ERROR "Unexpected BLES00532 render pacing loop")
endif()
string(REPLACE "${load_interval}"
    "ctx->gpr[9] = band_render_interval(vm_read32(ctx->gpr[3] + 0xDC));"
    paced_wait "${wait_code}")
string(REPLACE "${wait_code}" "${paced_wait}" render_code "${render_code}")
set(paced_unit "${CMAKE_CURRENT_BINARY_DIR}/band_render_pacing.cpp")
file(GENERATE OUTPUT "${paced_unit}" CONTENT
    "extern \"C\" unsigned band_render_interval(unsigned);\n${render_code}")
set_source_files_properties("${render_unit}" PROPERTIES HEADER_FILE_ONLY TRUE)
get_source_file_property(unit_options "${render_unit}" COMPILE_OPTIONS)
if(unit_options)
    set_source_files_properties("${paced_unit}" PROPERTIES COMPILE_OPTIONS "${unit_options}")
endif()
target_sources(${PORT_TARGET} PRIVATE "${paced_unit}")

if(BAND_FRAME_PROFILE)
    # Only the virtual dispatch entry is redirected. Direct calls still
    # refer to the unmodified TrackWatcher implementation.
    set_property(SOURCE "${RECOMP_DIR}/ppu_recomp_table.cpp" APPEND PROPERTY
        COMPILE_DEFINITIONS func_002D6568=band_observe_track_poll)
    target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/track_poll.cpp")
endif()
