# Preserve the SDK's flip and FIFO ordering. Keep deadlines in sixtieths
# of a millisecond so a whole second contains exactly 60 guest ticks.
# The event still wakes immediately. Bound idle polling to the resolution
# of GetTickCount64 so an early flip cannot cost a quarter of a frame.
set(clock_source "${CMAKE_CURRENT_SOURCE_DIR}/main.cpp")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${clock_source}")
file(READ "${clock_source}" clock_code)
function(band_clock_site before after)
    string(FIND "${clock_code}" "${before}" first)
    string(FIND "${clock_code}" "${before}" last REVERSE)
    if(first EQUAL -1 OR NOT first EQUAL last)
        message(FATAL_ERROR "Review frame clock site: ${before}")
    endif()
    string(REPLACE "${before}" "${after}" result "${clock_code}")
    set(clock_code "${result}" PARENT_SCOPE)
endfunction()

band_clock_site("ULONGLONG next_tick = GetTickCount64();"
    "constexpr ULONGLONG guest_refresh_hz = 60;\n    ULONGLONG next_tick = GetTickCount64() * guest_refresh_hz;")
band_clock_site("ULONGLONG now = GetTickCount64();" "ULONGLONG now = GetTickCount64() * guest_refresh_hz;")
band_clock_site("next_tick += 16;" "next_tick += 1000;")
band_clock_site("cellGcm_fifo_kick_wait(4);" "cellGcm_fifo_kick_wait(1);")
band_clock_site("Nothing kicks:\n         * the same 4 ms." "Poll after 1 ms without a kick.")

set(clock_adapter "${CMAKE_CURRENT_BINARY_DIR}/band_linux_main.cpp")
file(GENERATE OUTPUT "${clock_adapter}" CONTENT "${clock_code}")
set_property(SOURCE "${clock_source}" PROPERTY HEADER_FILE_ONLY ON)
target_sources(${PORT_TARGET} PRIVATE "${clock_adapter}")
set_source_files_properties("${clock_adapter}" PROPERTIES
    INCLUDE_DIRECTORIES "${CMAKE_CURRENT_SOURCE_DIR}"
    COMPILE_DEFINITIONS "rsx_vulkan_backend_init=band_initialize_vulkan_display;ppu_load_elf=band_load_program")
