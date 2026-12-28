# Adapt only the Windows template's timing loop. Keep flip ordering, FIFO
# drains, controller polling and the existing source definitions intact.
set(template_main "${CMAKE_CURRENT_SOURCE_DIR}/main.cpp")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${template_main}")
file(READ "${template_main}" runner)
function(band_clock_site original replacement)
    string(FIND "${runner}" "${original}" first)
    string(FIND "${runner}" "${original}" last REVERSE)
    if(first EQUAL -1 OR NOT first EQUAL last)
        message(FATAL_ERROR "Review the Windows frame clock for this SDK")
    endif()
    string(REPLACE "${original}" "${replacement}" patched "${runner}")
    set(runner "${patched}" PARENT_SCOPE)
endfunction()
band_clock_site("static DWORD WINAPI frame_clock(LPVOID)" [=[
extern "C" void *cellGcm_fifo_kick_event(void);
extern "C" unsigned band_wait_vblank(void (*wait)(unsigned), void *(*event)(void));
static DWORD WINAPI frame_clock(LPVOID)]=])
band_clock_site("    ULONGLONG next_tick = GetTickCount64();" "")
band_clock_site([=[        cellGcm_fifo_kick_wait(4);
        ULONGLONG now = GetTickCount64();

        int fired = 0;
        while ((long long)(now - next_tick) >= 0 && fired < 240) {]=] [=[
        const unsigned due = band_wait_vblank(cellGcm_fifo_kick_wait, cellGcm_fifo_kick_event);
        for (unsigned fired = 0; fired < due; ++fired) {]=])
band_clock_site([=[            next_tick += 16;             /* ~60 Hz */
            fired++;
        }
        if (fired >= 240) next_tick = now;   /* fell too far behind -- resync */]=] "        }")
set(clock_main "${CMAKE_CURRENT_BINARY_DIR}/band_frame_runner.cpp")
file(GENERATE OUTPUT "${clock_main}" CONTENT "${runner}")
get_source_file_property(definitions "${template_main}" COMPILE_DEFINITIONS)
set_source_files_properties("${template_main}" PROPERTIES HEADER_FILE_ONLY TRUE)
set_source_files_properties("${clock_main}" PROPERTIES COMPILE_DEFINITIONS "${definitions}"
    INCLUDE_DIRECTORIES "${CMAKE_CURRENT_SOURCE_DIR}")
target_sources(${PORT_TARGET} PRIVATE "${clock_main}")
