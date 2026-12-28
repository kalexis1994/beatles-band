# Wrap the host thread lifetime, including the PPU's setjmp exit path.
# Each asynchronous Windows SPU job runs on a dedicated host thread.
function(band_audio_worker path begin_site end_site identity)
    set(original "${PS3RECOMP_DIR}/runtime/${path}")
    get_filename_component(directory "${original}" DIRECTORY)
    get_filename_component(name "${original}" NAME)
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${original}")
    file(READ "${original}" code)
    foreach(site IN ITEMS "${begin_site}" "${end_site}")
        string(FIND "${code}" "${site}" first)
        string(FIND "${code}" "${site}" last REVERSE)
        if(first EQUAL -1 OR NOT first EQUAL last)
            message(FATAL_ERROR "Review the audio worker lifetime in ${name}")
        endif()
    endforeach()
    string(REPLACE "${begin_site}" "${begin_site}
    extern void *band_begin_audio_worker(unsigned long long, unsigned int);
    extern void band_end_audio_worker(void *);
    void *const band_audio_task = band_begin_audio_worker(${identity});" code "${code}")
    string(REPLACE "${end_site}" "band_end_audio_worker(band_audio_task);
    ${end_site}" code "${code}")
    set(adapted "${CMAKE_CURRENT_BINARY_DIR}/band_${name}")
    file(GENERATE OUTPUT "${adapted}" CONTENT "${code}")
    set_source_files_properties("${original}" TARGET_DIRECTORY ps3recomp_runtime PROPERTIES HEADER_FILE_ONLY TRUE)
    set_source_files_properties("${adapted}" TARGET_DIRECTORY ps3recomp_runtime PROPERTIES INCLUDE_DIRECTORIES "${directory}")
    target_sources(ps3recomp_runtime PRIVATE "${adapted}")
endfunction()

band_audio_worker(syscalls/sys_ppu_thread.c
    "ps3_thread_name(\"ppu %s\", info->name);" "ps3_tprof_thread_exit();" "info->entry_addr, 0")
band_audio_worker(spu/spu_workload.c
    "ps3_thread_name(\"spu job\");" "/* Nothing on this stack may stay in the lock-line reserver set. */"
    "0, ((spu_async_job *)p)->image_id")
target_link_libraries(${PORT_TARGET} PRIVATE avrt)
