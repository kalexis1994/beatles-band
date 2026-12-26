# Reject stale lifts before linking a build with the old queue limit.
# The PPU unit containing the writer depends on the selected chunk count.
function(band_check_multistream_writer)
    foreach(unit IN LISTS RECOMP_SOURCES)
        file(READ "${unit}" code)
        string(FIND "${code}" "if (band_multistream_four_block_queue)" guard)
        if(NOT guard EQUAL -1)
            set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${unit}")
            return()
        endif()
    endforeach()
    message(FATAL_ERROR "Regenerate the PPU with --insn-patches native/multistream_queue.json (docs/feasibility.md)")
endfunction()

band_check_multistream_writer()
