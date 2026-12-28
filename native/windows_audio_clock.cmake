# The SDK exposes audio_pace.h, but its Windows mixer has no pacing callback.
# Build a private translation unit with just that integration point. Require
# the exact loop contract so an SDK update cannot silently disable pacing.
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
if(BAND_FRAME_PROFILE)
    string(REPLACE "        audio_mix_one_block();" [=[        audio_mix_one_block();
        _Static_assert(CELL_AUDIO_BLOCK_SAMPLES == 256 && CELL_AUDIO_SAMPLE_RATE == 48000,
                       "Review the rhythm trace timebase");
        extern void band_mixed_blocks(unsigned long long count);
        band_mixed_blocks(blocks);]=] measured_audio "${paced_code}")
    if(measured_audio STREQUAL paced_code)
        message(FATAL_ERROR "Review the mixer block counter for rhythm profiling")
    endif()
    set(paced_code "${measured_audio}")
endif()
