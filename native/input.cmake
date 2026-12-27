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
