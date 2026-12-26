# The SDK exposes audio_pace.h, but its Windows mixer has no pacing callback.
# Build a private translation unit with just that integration point. Require
# the exact loop contract so an SDK update cannot silently disable pacing.
set(audio_dir "${PS3RECOMP_DIR}/libs/audio")
set(audio_source "${audio_dir}/cellAudio.c")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${audio_source}")
file(READ "${audio_source}" audio_code)
set(device_poll [=[    unsigned long long blocks = 0;
    while (s_mix_thread_running) {
        const int room = audio_backend_room();]=])
set(paced_poll [=[    unsigned long long blocks = 0;
#if AUDIO_BACKEND_WASAPI
    BandAudioClock clock __attribute__((cleanup(band_audio_clock_stop))) = band_audio_clock_start();
#endif
    while (s_mix_thread_running) {
        const int room = audio_backend_room();
#if AUDIO_BACKEND_WASAPI
        if (room >= CELL_AUDIO_BLOCK_SAMPLES && (UINT32)room <= s_wasapi_buf_frames &&
            !band_audio_block_due(&clock, (s_wasapi_buf_frames - (UINT32)room) / CELL_AUDIO_BLOCK_SAMPLES))
            continue;
#endif]=])
string(REPLACE "${device_poll}" "${paced_poll}" paced_code "${audio_code}")
if(paced_code STREQUAL audio_code)
    message(FATAL_ERROR "Review the Windows cellAudio mixer loop for this PS3Recomp version")
endif()
set(paced_source "${CMAKE_CURRENT_BINARY_DIR}/cell_audio_windows.c")
file(GENERATE OUTPUT "${paced_source}" CONTENT "${paced_code}")
set_source_files_properties("${audio_source}" TARGET_DIRECTORY ps3recomp_runtime
    PROPERTIES HEADER_FILE_ONLY TRUE)
set_source_files_properties("${paced_source}" TARGET_DIRECTORY ps3recomp_runtime
    PROPERTIES INCLUDE_DIRECTORIES "${audio_dir}" COMPILE_OPTIONS "/FI${CMAKE_CURRENT_LIST_DIR}/windows_audio_clock.h")
target_sources(ps3recomp_runtime PRIVATE "${paced_source}")
