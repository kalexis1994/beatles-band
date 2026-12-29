target_link_libraries(${PORT_TARGET} PRIVATE runtimeobject comctl32 userenv ws2_32 bcrypt ntdll
    user32 gdi32 winmm imm32 ole32 oleaut32 version uuid advapi32 setupapi shell32 dinput8)
target_sources(${PORT_TARGET} PRIVATE
    "${CMAKE_CURRENT_LIST_DIR}/panel_blend.cpp"
    "${CMAKE_CURRENT_LIST_DIR}/display_window.cpp"
    "${CMAKE_CURRENT_LIST_DIR}/vertex_compiler.cpp"
    "${CMAKE_CURRENT_LIST_DIR}/desktop_controls.cpp"
    "${CMAKE_CURRENT_LIST_DIR}/windows_input_pane.cpp"
    "${CMAKE_CURRENT_LIST_DIR}/control_art.cpp")
# Resolve the optional compiler only from the Windows SDK used by this build.
file(TO_CMAKE_PATH "$ENV{WindowsSdkVerBinPath}" windows_sdk_bin)
if(IS_ABSOLUTE "${windows_sdk_bin}" AND EXISTS "${windows_sdk_bin}/x64/dxcompiler.dll")
    set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/vertex_compiler.cpp"
        APPEND PROPERTY COMPILE_DEFINITIONS BAND_DXC_PATH=L"${windows_sdk_bin}/x64/dxcompiler.dll")
endif()
# Compile the SDK pad implementation once, inside the XInput ABI adapter.
set_property(SOURCE "${PS3RECOMP_DIR}/libs/input/cellPad.c" TARGET_DIRECTORY ps3recomp_runtime
    PROPERTY HEADER_FILE_ONLY ON)
target_sources(ps3recomp_runtime PRIVATE "${CMAKE_CURRENT_LIST_DIR}/desktop_ports.c")
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/desktop_ports.c" TARGET_DIRECTORY ps3recomp_runtime
    APPEND PROPERTY INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/input")
target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/fragment_pipeline.cpp" "${CMAKE_CURRENT_LIST_DIR}/menu_draw.cpp")
# Let the desktop adapter apply the saved mode before the first visible frame.
set(window_source "${PS3RECOMP_DIR}/libs/video/rsx_null_backend.c")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${window_source}")
file(READ "${window_source}" window_code)
string(REPLACE "WS_OVERLAPPEDWINDOW | WS_VISIBLE," "WS_OVERLAPPEDWINDOW,"
    hidden_window_code "${window_code}")
if(hidden_window_code STREQUAL window_code)
    message(FATAL_ERROR "Review window creation for this PS3Recomp SDK")
endif()
set(window_adapter "${CMAKE_CURRENT_BINARY_DIR}/startup_window.c")
file(GENERATE OUTPUT "${window_adapter}" CONTENT "${hidden_window_code}")
set_property(SOURCE "${window_source}" TARGET_DIRECTORY ps3recomp_runtime PROPERTY HEADER_FILE_ONLY ON)
target_sources(ps3recomp_runtime PRIVATE "${window_adapter}")
set_property(SOURCE "${window_adapter}" TARGET_DIRECTORY ps3recomp_runtime
    APPEND PROPERTY INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/video")
# Apply port adaptations to the live renderer only.
include("${CMAKE_CURRENT_LIST_DIR}/live_renderer.cmake")
set_property(SOURCE "${PS3RECOMP_DIR}/libs/video/rsx_live_draw.c" TARGET_DIRECTORY ps3recomp_runtime
    PROPERTY HEADER_FILE_ONLY ON)
target_sources(ps3recomp_runtime PRIVATE "${CMAKE_CURRENT_LIST_DIR}/live_scene.c")
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/live_scene.c" TARGET_DIRECTORY ps3recomp_runtime
    APPEND PROPERTY INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/video" "${CMAKE_CURRENT_BINARY_DIR}")
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/live_scene.c" TARGET_DIRECTORY ps3recomp_runtime
    APPEND PROPERTY COMPILE_DEFINITIONS
        rsx_dispatch_init=band_init_menu_draw
        rsx_dsp_get_texture=band_read_binding)
