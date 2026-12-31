# Keep the SPU, adapters, dispatch table and replacement units (animation,
# pacing and audio) at Release speed. Apply size optimization only to the
# remaining generated PPU units, after all replacements have been selected.
option(BAND_HYBRID_MODULE "Optimize less time-sensitive PPU code for size" ON)
if(BAND_HYBRID_MODULE AND CMAKE_CXX_COMPILER_ID STREQUAL "Clang")
    set(speed_units 017 018 028 029 031 033 034)
    # On SteamOS these units dominate out-of-line guest memory access
    # samples on the PPU thread during dense stage draws.
    if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
        list(APPEND speed_units 037 038 063)
    endif()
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
    list(LENGTH speed_units speed_count)
    math(EXPR expected_compact "55 - ${speed_count}")
    if(NOT compact_count EQUAL expected_compact)
        message(FATAL_ERROR "Review hybrid PPU partition after changing the generated units")
    endif()
    set_property(SOURCE ${compact_units} APPEND PROPERTY COMPILE_OPTIONS
        "$<$<CONFIG:Release>:$<$<BOOL:${MSVC}>:/clang:>-Oz>")
endif()
