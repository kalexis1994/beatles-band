@echo off
setlocal
cd /d "%~dp0.." || exit /b 1
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not defined VSCMD_VER (
    for /f "tokens=*" %%i in ('"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath') do call "%%i\VC\Auxiliary\Build\vcvars64.bat"
)
if not defined VSCMD_VER exit /b 1
set "PATH=%CD%\local\llvm-22\bin;%CD%\.venv\Scripts;%PATH%"
set "WORK=%CD%\build\bles00532"
set "ENGINE_BUILD=%WORK%\optimized"
set "ENGINE_TARGET=dist"
if defined BAND_PACKAGED_MODULE_SHA256 (
    set "ENGINE_BUILD=%WORK%\hybrid-engine"
    set "ENGINE_TARGET=MyGameRecomp"
)
python tools\ppu_probe.py || exit /b 1
cmake -P native\game_module\engine_header.cmake || exit /b 1
cmake -S references\ps3recomp\templates\project -B "%ENGINE_BUILD%" -G Ninja ^
    "-DRECOMP_DIR:PATH=%CD%\build\engine-abi" -DPORT_ENABLE_SPU=OFF ^
    "-DPORT_EXTENSIONS=%CD%\native\boot.cmake" ^
    -DCMAKE_C_COMPILER=clang-cl -DCMAKE_CXX_COMPILER=clang-cl ^
    -DCMAKE_BUILD_TYPE=Release "-DCMAKE_CXX_FLAGS_RELEASE=/O2 /DNDEBUG /bigobj" || exit /b 1
if not defined BAND_BUILD_JOBS set "BAND_BUILD_JOBS=4"
cmake --build "%ENGINE_BUILD%" --target %ENGINE_TARGET% -j %BAND_BUILD_JOBS%
exit /b %errorlevel%
