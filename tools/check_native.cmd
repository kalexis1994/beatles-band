@echo off
setlocal
cd /d "%~dp0.."
set "SDK=references\ps3recomp"
set "PROBE=build\ppu-probe"
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not defined VSCMD_VER (
    for /f "tokens=*" %%i in ('"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath') do call "%%i\VC\Auxiliary\Build\vcvars64.bat"
)
if not defined VSCMD_VER exit /b 1
set "PATH=%CD%\local\llvm-22\bin;%CD%\.venv\Scripts;%PATH%"
cmake -S %SDK% -B build\runtime -G Ninja -DCMAKE_C_COMPILER=clang-cl -DCMAKE_CXX_COMPILER=clang-cl -DCMAKE_BUILD_TYPE=Release || exit /b 1
cmake --build build\runtime --target ps3recomp_runtime -j 6 || exit /b 1
python tools\ppu_probe.py || exit /b 1
clang-cl /nologo /O2 /TP /std:c++20 /I%PROBE% /I%SDK%\runtime\ppu /Fo%PROBE%\ /Fe%PROBE%\probe.exe tests\ppu_probe.cpp %PROBE%\ppu_recomp.c || exit /b 1
%PROBE%\probe.exe || exit /b 1
if /i "%~1"=="full" (
    cmake -P tests\profile_defaults.cmake || exit /b 1
    cmake -S tests\hybrid_profile -B %PROBE%\hybrid-profile -G Ninja || exit /b 1
    clang-cl /nologo /std:c++20 /MD /O2 /D_CRT_SECURE_NO_WARNINGS /Inative /Fo%PROBE%\ /Fe%PROBE%\desktop-restart.exe tests\desktop_restart.cpp native\desktop_startup.cpp user32.lib || exit /b 1
    pushd %PROBE% || exit /b 1
    desktop-restart.exe || exit /b 1
    popd
    set "CI=1"
    setlocal
    set "CC=clang"
    python references\ps3recomp\tools\test_edat_guest_klicensee.py || exit /b 1
    endlocal
    python references\ps3recomp\tools\check_ppu_scaffold.py || exit /b 1
    python references\ps3recomp\tools\test_spu_program_pipeline.py || exit /b 1
    python -m unittest discover -s tests -v || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /I%SDK%\include /I%SDK%\libs\video /Fo%PROBE%\ /Fe%PROBE%\vertex-fetch-test.exe %SDK%\libs\video\tests\test_vertex_fetch_plan.c %SDK%\libs\video\rsx_vertex_compact.c %SDK%\libs\video\rsx_dispatch.c || exit /b 1
    %PROBE%\vertex-fetch-test.exe || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /Inative /Fo%PROBE%\ /Fe%PROBE%\bindings-test.exe tests\scene_bindings.c || exit /b 1
    %PROBE%\bindings-test.exe || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /Inative /Fo%PROBE%\ /Fe%PROBE%\retirement-test.exe tests\frame_retirement.c || exit /b 1
    %PROBE%\retirement-test.exe || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /Inative /Fo%PROBE%\ /Fe%PROBE%\surface-lifetime-test.exe tests\surface_lifetime.c || exit /b 1
    %PROBE%\surface-lifetime-test.exe || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /Inative /Fo%PROBE%\ /Fe%PROBE%\texture-layout-test.exe tests\vulkan_texture_layout.c || exit /b 1
    %PROBE%\texture-layout-test.exe || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /Inative /Fo%PROBE%\ /Fe%PROBE%\batch-rotation-test.exe tests\vulkan_batch_rotation.c || exit /b 1
    %PROBE%\batch-rotation-test.exe || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /Inative /Fo%PROBE%\ /Fe%PROBE%\material-set-test.exe tests\vulkan_material_set.c || exit /b 1
    %PROBE%\material-set-test.exe || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /Inative /Fo%PROBE%\ /Fe%PROBE%\draw-packets-test.exe tests\gcm_draw_packets.c || exit /b 1
    %PROBE%\draw-packets-test.exe || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /Inative /Fo%PROBE%\ /Fe%PROBE%\target-lifetime-test.exe tests\vulkan_target_lifetime.c || exit /b 1
    %PROBE%\target-lifetime-test.exe || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /Inative /Fo%PROBE%\ /Fe%PROBE%\surface-extensions-test.exe tests\vulkan_surface_extensions.c || exit /b 1
    %PROBE%\surface-extensions-test.exe || exit /b 1
    cargo build --locked --release -p input-bridge || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /Inative /I%SDK%\include /I%SDK%\libs\video /Fo%PROBE%\ /Fe%PROBE%\interleaved-test.exe tests\interleaved_vertices.c tests\mesh_stream.c tests\transform_upload.c %SDK%\libs\video\rsx_vertex_compact.c %SDK%\libs\video\rsx_dispatch.c target\release\input_bridge.lib avrt.lib user32.lib gdi32.lib comctl32.lib userenv.lib ws2_32.lib bcrypt.lib ntdll.lib winmm.lib imm32.lib ole32.lib oleaut32.lib version.lib uuid.lib advapi32.lib setupapi.lib shell32.lib dinput8.lib || exit /b 1
    %PROBE%\interleaved-test.exe || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /I%SDK%\include /I%SDK%\libs\video /c %SDK%\libs\video\rsx_fp_decompiler.c /Fo%PROBE%\rsx_fp_decompiler.obj || exit /b 1
    clang-cl /nologo /std:c++20 /MD /O2 /Inative /I%SDK%\include /I%SDK%\libs\input /I%SDK%\libs\video /Fo%PROBE%\ /Fe%PROBE%\input-test.exe tests\desktop_input.cpp tests\fragment_bindings.cpp native\fragment_pipeline.cpp %PROBE%\rsx_fp_decompiler.obj native\desktop_controls.cpp native\control_art.cpp native\pad_report.cpp native\pad_connection.cpp target\release\input_bridge.lib avrt.lib user32.lib gdi32.lib comctl32.lib userenv.lib ws2_32.lib bcrypt.lib ntdll.lib winmm.lib imm32.lib ole32.lib oleaut32.lib version.lib uuid.lib advapi32.lib setupapi.lib shell32.lib dinput8.lib || exit /b 1
    %PROBE%\input-test.exe || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /I%SDK%\include /I%SDK%\libs\input /Fo%PROBE%\ /Fe%PROBE%\ports-test.exe tests\desktop_ports.c user32.lib || exit /b 1
    %PROBE%\ports-test.exe || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /Inative /I%SDK%\libs\audio /Fo%PROBE%\ /Fe%PROBE%\clock-test.exe tests\windows_audio_clock.c || exit /b 1
    %PROBE%\clock-test.exe || exit /b 1
    cargo build --locked --release -p spu-services || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /I%SDK%\include /I%SDK%\runtime\spu /I%SDK%\libs\spurs /Fo%PROBE%\ /Fe%PROBE%\spu-test.exe tests\spu_services.c native\spurs_queue.c native\mixer_codec.c native\mixer_effects.c target\release\spu_services.lib userenv.lib ws2_32.lib bcrypt.lib ntdll.lib || exit /b 1
    %PROBE%\spu-test.exe || exit /b 1
    cmake -DPS3RECOMP_DIR=%SDK% -DBAND_PROBE=%PROBE% -P native\event_flags.cmake || exit /b 1
    clang-cl /nologo /std:c17 /MD /O2 /Inative /I%PROBE% /I%SDK%\include /I%SDK%\libs\spurs /Fo%PROBE%\ /Fe%PROBE%\event-flags.exe tests\event_flags.c target\release\spu_services.lib userenv.lib ws2_32.lib bcrypt.lib ntdll.lib || exit /b 1
    %PROBE%\event-flags.exe >nul || exit /b 1
)
