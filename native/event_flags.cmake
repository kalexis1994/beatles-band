# Replace only the host lock registry. Keep the SDK's guest flag protocol,
# including its predicate loop after condition-variable wakes.
set(spurs_directory "${PS3RECOMP_DIR}/libs/spurs")
set(spurs_original "${spurs_directory}/cellSpurs.c")
set(spurs_source "${CMAKE_CURRENT_BINARY_DIR}/band_spurs.c")
file(READ "${spurs_original}" spurs_code)

function(band_replace_spurs_range start_marker end_marker replacement)
    string(FIND "${spurs_code}" "${start_marker}" first)
    string(FIND "${spurs_code}" "${end_marker}" last)
    string(FIND "${spurs_code}" "${start_marker}" first_reverse REVERSE)
    string(FIND "${spurs_code}" "${end_marker}" last_reverse REVERSE)
    if(first LESS 0 OR last LESS_EQUAL first OR NOT first EQUAL first_reverse OR NOT last EQUAL last_reverse)
        message(FATAL_ERROR "Review SPURS integration at ${start_marker}")
    endif()
    string(SUBSTRING "${spurs_code}" 0 ${first} prefix)
    string(SUBSTRING "${spurs_code}" ${last} -1 suffix)
    set(spurs_code "${prefix}${replacement}${suffix}" PARENT_SCOPE)
endfunction()

band_replace_spurs_range("#define MAX_EVENT_FLAGS 64" "static inline void ef_lock("
    "#include \"${CMAKE_CURRENT_LIST_DIR}/event_flag_locks.h\"\n")
band_replace_spurs_range("    /* Re-initialization: recycle the sync slot. */"
    "    for (uint32_t o = 0; o < EF_GUEST_SIZE;"
    "    EventFlagSync* sync = ef_sync_get(eventFlag_ea);\n    ef_lock(sync);\n")
band_replace_spurs_range("    EventFlagSync* sync = ef_sync_alloc(eventFlag_ea);"
    "    printf(\"[cellSpurs] EventFlagInitialize(clearMode=" "    ef_unlock(sync);\n")
string(REGEX MATCHALL "&s_ef_ppu_waiters" waiter_sites "${spurs_code}")
list(LENGTH waiter_sites waiter_count)
if(NOT waiter_count EQUAL 2 OR NOT spurs_code MATCHES "ef_wait_timed\\(sync, 2\\)")
    message(FATAL_ERROR "Review SPURS event flag wait and wake protocol")
endif()
string(REPLACE "&s_ef_ppu_waiters" "&sync->waiters" spurs_code "${spurs_code}")
if(CMAKE_SCRIPT_MODE_FILE)
    # Exercise the actual SDK entry points with synthetic guest memory.
    set(probe "")
    foreach(pair IN ITEMS
        "static inline void ef_lock(|static void spurs_ef_set_locked("
        "s32 cellSpursEventFlagInitialize(|s32 cellSpursEventFlagAttachLv2EventQueue("
        "s32 cellSpursEventFlagTryWait(|s32 cellSpursEventFlagClear(")
        string(REPLACE "|" ";" markers "${pair}")
        list(GET markers 0 start)
        list(GET markers 1 stop)
        string(FIND "${spurs_code}" "${start}" first)
        string(FIND "${spurs_code}" "${stop}" last)
        if(first LESS 0 OR last LESS_EQUAL first)
            message(FATAL_ERROR "Review SPURS probe at ${start}")
        endif()
        math(EXPR length "${last} - ${first}")
        string(SUBSTRING "${spurs_code}" ${first} ${length} fragment)
        string(APPEND probe "${fragment}")
    endforeach()
    file(WRITE "${BAND_PROBE}/event_flag_probe.inc" "${probe}")
    return()
endif()
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${spurs_original}")
file(GENERATE OUTPUT "${spurs_source}" CONTENT "${spurs_code}")
set_source_files_properties("${spurs_original}" TARGET_DIRECTORY ps3recomp_runtime
    PROPERTIES HEADER_FILE_ONLY TRUE)
set_source_files_properties("${spurs_source}" TARGET_DIRECTORY ps3recomp_runtime
    PROPERTIES INCLUDE_DIRECTORIES "${spurs_directory}")
target_sources(ps3recomp_runtime PRIVATE "${spurs_source}")
