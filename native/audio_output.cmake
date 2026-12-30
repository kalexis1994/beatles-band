# Adapt a private copy of the SDK mixer. Reopen on the mixer thread so no
# device handle can be released during a block submission.
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/register_game_services.cpp" APPEND PROPERTY
    COMPILE_DEFINITIONS BAND_DESKTOP_AUDIO=1)
set(audio_dir "${PS3RECOMP_DIR}/libs/audio")
set(audio_source "${audio_dir}/cellAudio.c")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${audio_source}")
file(READ "${audio_source}" audio_code)
if(WIN32)
    include("${CMAKE_CURRENT_LIST_DIR}/windows_audio_clock.cmake")
else()
    set(paced_code "${audio_code}")
endif()

function(band_audio_replace original replacement)
    string(REPLACE "${original}" "${replacement}" updated "${paced_code}")
    if(updated STREQUAL paced_code)
        message(FATAL_ERROR "Review SDK audio integration: ${original}")
    endif()
    set(paced_code "${updated}" PARENT_SCOPE)
endfunction()

band_audio_replace("static int audio_backend_init(void)" "static int audio_open_device(int use_preference)")
band_audio_replace("s_sdl_audio_dev = SDL_OpenAudioDevice(NULL, 0, &want, &have, 0);" [=[
    extern int band_output_key(char*, unsigned);
    char key[4096] = {0};
    const char* name = use_preference && band_output_key(key, 4096) ? key : NULL;
    s_sdl_audio_dev = SDL_OpenAudioDevice(name, 0, &want, &have, 0);]=])
band_audio_replace([=[hr = enumerator->lpVtbl->GetDefaultAudioEndpoint(enumerator, eRender,
                                                      eConsole, &device);]=] [=[
    extern int band_output_key(WCHAR*, unsigned);
    WCHAR key[4096] = {0};
    hr = use_preference && band_output_key(key, 4096)
        ? enumerator->lpVtbl->GetDevice(enumerator, key, &device)
        : enumerator->lpVtbl->GetDefaultAudioEndpoint(enumerator, eRender, eConsole, &device);]=])
band_audio_replace("hr = CoInitializeEx(NULL, COINIT_MULTITHREADED);" [=[
    static _Thread_local int initialized = 0;
    hr = initialized ? S_OK : CoInitializeEx(NULL, COINIT_MULTITHREADED);
    initialized = SUCCEEDED(hr);]=])
band_audio_replace("static UINT32               s_wasapi_buf_frames = 0;" [=[static UINT32               s_wasapi_buf_frames = 0;
static int band_endpoint_lost = 0;]=])
band_audio_replace("/* Device gone (AUDCLNT_E_DEVICE_INVALIDATED" [=[band_endpoint_lost = 1;
        /* Device gone (AUDCLNT_E_DEVICE_INVALIDATED]=])
band_audio_replace("#endif /* AUDIO_BACKEND_WASAPI */" [=[#endif /* AUDIO_BACKEND_WASAPI */

extern int band_reopen_output(int lost);
extern void band_output_fallback(int active);
static int audio_backend_init(void) {
#if AUDIO_BACKEND_WASAPI
    band_endpoint_lost = 0;
#endif
    const int failed = audio_open_device(1) < 0;
    band_output_fallback(failed);
    if (!failed) return 0;
    audio_backend_shutdown();
    fprintf(stderr, "[audio] Output unavailable, trying system default\n");
    if (!audio_open_device(0)) return 0;
    audio_backend_shutdown();
    return -1;
}

static void band_refresh_output(void) {
#if AUDIO_BACKEND_WASAPI
    const int lost = !s_wasapi_client || band_endpoint_lost;
#else
    const int lost = !s_sdl_audio_dev || SDL_GetAudioDeviceStatus(s_sdl_audio_dev) == SDL_AUDIO_STOPPED;
#endif
    if (!band_reopen_output(lost)) return;
    audio_backend_shutdown();
    if (audio_backend_init() < 0)
        fprintf(stderr, "[audio] Cannot reopen audio output\n");
}]=])
band_audio_replace("while (s_mix_thread_running) {" "while (s_mix_thread_running) {\n        band_refresh_output();")
if(BAND_SONG_BENCHMARK AND CMAKE_SYSTEM_NAME STREQUAL "Linux")
    # The SDL counter is optional and resets every second. Count completed
    # blocks independently so the song clock never depends on AUDIO_PEAK.
    band_audio_replace("        audio_mix_one_block();" [=[        audio_mix_one_block();
        _Static_assert(CELL_AUDIO_BLOCK_SAMPLES == 256 && CELL_AUDIO_SAMPLE_RATE == 48000,
                       "Review the rhythm trace timebase");
        extern void band_mixed_blocks(unsigned long long);
        static unsigned long long benchmark_blocks;
        band_mixed_blocks(++benchmark_blocks);
        if (getenv("PS3_MUTE")) memset(s_mix_buffer, 0, sizeof(s_mix_buffer));]=])
endif()
set(paced_source "${CMAKE_CURRENT_BINARY_DIR}/cell_audio_output.c")
file(GENERATE OUTPUT "${paced_source}" CONTENT "${paced_code}")
set_source_files_properties("${audio_source}" TARGET_DIRECTORY ps3recomp_runtime
    PROPERTIES HEADER_FILE_ONLY TRUE)
set_source_files_properties("${paced_source}" TARGET_DIRECTORY ps3recomp_runtime
    PROPERTIES INCLUDE_DIRECTORIES "${audio_dir}")
if(WIN32)
    set_property(SOURCE "${paced_source}" TARGET_DIRECTORY ps3recomp_runtime APPEND PROPERTY
        COMPILE_OPTIONS "/FI${CMAKE_CURRENT_LIST_DIR}/windows_audio_clock.h")
endif()
target_sources(ps3recomp_runtime PRIVATE "${paced_source}")
