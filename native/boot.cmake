target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/register_game_services.cpp")
include("${CMAKE_CURRENT_LIST_DIR}/regional_instructions.cmake")
if(WIN32 OR (CMAKE_SYSTEM_NAME STREQUAL "Linux" AND PS3RECOMP_RSX_VULKAN))
    include("${CMAKE_CURRENT_LIST_DIR}/instrument_input.cmake")
    include("${CMAKE_CURRENT_LIST_DIR}/microphone_playback.cmake")
    include("${CMAKE_CURRENT_LIST_DIR}/audio_output.cmake")
endif()
if(WIN32)
    include("${CMAKE_CURRENT_LIST_DIR}/audio_workers.cmake")
    include("${CMAKE_CURRENT_LIST_DIR}/input.cmake")
    include("${CMAKE_CURRENT_LIST_DIR}/desktop_startup.cmake")
    # Only the template's frame clock should use the live engine.
    target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/live_display.cpp")
    set_property(SOURCE "${CMAKE_CURRENT_SOURCE_DIR}/main.cpp" APPEND PROPERTY COMPILE_DEFINITIONS
        rsx_d3d12_backend_init=initialize_live_display
        rsx_d3d12_backend_present=present_live_display
        rsx_d3d12_backend_pump_messages=rsx_null_backend_pump_messages)
    include("${CMAKE_CURRENT_LIST_DIR}/frame_clock.cmake")
    include("${CMAKE_CURRENT_LIST_DIR}/render_pacing.cmake")
    include("${CMAKE_CURRENT_LIST_DIR}/animation_steps.cmake")
elseif(CMAKE_SYSTEM_NAME STREQUAL "Linux" AND PS3RECOMP_RSX_VULKAN)
    include("${CMAKE_CURRENT_LIST_DIR}/linux_desktop.cmake")
endif()
include("${CMAKE_CURRENT_LIST_DIR}/spu_services.cmake")
