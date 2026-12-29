@echo off
setlocal
cd /d "%~dp0.." || exit /b 1
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not defined VSCMD_VER (
    for /f "tokens=*" %%i in ('"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath') do call "%%i\VC\Auxiliary\Build\vcvars64.bat"
)
if not defined VSCMD_VER exit /b 1
set "PATH=%CD%\local\llvm-22\bin;%ProgramFiles%\LLVM\bin;%PATH%"
if "%~1"=="--check" (
    where clang-cl.exe >nul || exit /b 1
    where cmake.exe >nul || exit /b 1
    where ninja.exe >nul || exit /b 1
    where rc.exe >nul || exit /b 1
    where lib.exe >nul || exit /b 1
    python.exe -I -c "import sys; sys.exit(sys.version_info < (3, 10))" || exit /b 1
    exit /b 0
)
cmake -S native\game_module -B build\game-module -G Ninja -DBAND_DISC_ID=%~1 -DCMAKE_BUILD_TYPE=Release -DCMAKE_C_COMPILER=clang-cl -DCMAKE_CXX_COMPILER=clang-cl || exit /b 1
if not defined BAND_BUILD_JOBS set "BAND_BUILD_JOBS=4"
cmake --build build\game-module -j %BAND_BUILD_JOBS% || exit /b 1
exit /b 0
