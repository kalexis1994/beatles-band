# Keep the SPU, adapters, dispatch table and replacement units (animation,
# pacing and audio) at Release speed. Apply size optimization only to the
# remaining generated PPU units, after all replacements have been selected.
option(BAND_HYBRID_MODULE "Optimize less time-sensitive PPU code for size" ON)
if(BAND_HYBRID_MODULE AND CMAKE_CXX_COMPILER_ID STREQUAL "Clang")
    set(speed_units 017 018 028 029 031 033 034)
    set(compact_units "")
    foreach(unit IN LISTS RECOMP_SOURCES)
        get_source_file_property(replaced "${unit}" HEADER_FILE_ONLY)
        if(NOT replaced AND unit MATCHES "/ppu_recomp_([0-9][0-9][0-9])\\.cpp$")
            if(NOT CMAKE_MATCH_1 IN_LIST speed_units)
                list(APPEND compact_units "${unit}")
            endif()
        endif()
    endforeach()
    list(LENGTH compact_units compact_count)
    if(NOT compact_count EQUAL 48)
        message(FATAL_ERROR "Review hybrid PPU partition after changing the generated units")
    endif()
    set_property(SOURCE ${compact_units} APPEND PROPERTY COMPILE_OPTIONS
        "$<$<CONFIG:Release>:$<$<BOOL:${MSVC}>:/clang:>-Oz>")
endif()
