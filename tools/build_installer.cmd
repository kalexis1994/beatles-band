@echo off
setlocal
cd /d "%~dp0.." || exit /b 1
set "ROOT=%CD%"
set "WIXDIR=%ROOT%\local\wix5"
set "WIX=%WIXDIR%\wix.exe"
set "UI=%WIXDIR%\.wix\extensions\WixToolset.UI.wixext\5.0.2\wixext5\WixToolset.UI.wixext.dll"
set "ART=%ROOT%\build\installer"
set "GAME=%ROOT%\build\bles00532\optimized\The Beatles Rock Band.exe"
set "BAND_PACKAGED_MODULE_SHA256="
set "BAND_EMBED_MODULE_KIT=1"
set "MODULE_DEFINE="
if "%~1"=="" goto engine_ready
if /i not "%~1"=="--hybrid" exit /b 1
if "%~2"=="" exit /b 1
set "MODULE_FILE=%~f2"
for /f "delims=" %%H in ('pwsh.exe -NoProfile -NonInteractive -Command "$ErrorActionPreference='Stop'; (Get-FileHash -LiteralPath $env:MODULE_FILE -Algorithm SHA256).Hash.ToLowerInvariant()"') do set "BAND_PACKAGED_MODULE_SHA256=%%H"
if not defined BAND_PACKAGED_MODULE_SHA256 exit /b 1
set "BAND_EMBED_MODULE_KIT="
set "GAME=%ROOT%\build\bles00532\hybrid-engine\The Beatles Rock Band.exe"
set MODULE_DEFINE=-d "GameModule=%MODULE_FILE%"
rem Relink the engine with the exact digest used by setup. The DLL stays outside Git.
call tools\build_windows.cmd || exit /b 1
:engine_ready
if not exist "%GAME%" (
    echo Run tools\build_windows.cmd to compile the standalone engine first.
    exit /b 1
)
if not exist "%WIX%" (
    dotnet tool install wix --tool-path "%WIXDIR%" --version 5.0.2 || exit /b 1
)
if not exist "%UI%" (
    pushd "%WIXDIR%" || exit /b 1
    "%WIX%" extension add WixToolset.UI.wixext/5.0.2
    if errorlevel 1 (popd & exit /b 1)
    popd
)
rem Resource personalization is only supported for our unsigned engine.
set "BAND_SETUP_ENGINE_SHA256="
for /f "delims=" %%H in ('pwsh.exe -NoProfile -NonInteractive -Command "if ((Get-AuthenticodeSignature -LiteralPath $env:GAME).Status -eq 'NotSigned') { (Get-FileHash -LiteralPath $env:GAME -Algorithm SHA256).Hash }"') do set "BAND_SETUP_ENGINE_SHA256=%%H"
if not defined BAND_SETUP_ENGINE_SHA256 (
    echo Icon customization requires the unsigned engine build.
    exit /b 1
)
cargo build --locked --release --target-dir target -p game-setup --lib --bin setup-art || exit /b 1
cargo build --locked --release --target-dir target -p desktop-updates --bins || exit /b 1
for /f "delims=" %%V in ('target\release\sign-update.exe version') do set "RELEASE_VERSION=%%V"
if not defined RELEASE_VERSION exit /b 1
target\release\setup-art.exe "%ART%" || exit /b 1
if not exist out mkdir out
"%WIX%" build installer\windows\Package.wxs installer\windows\Dialogs.wxs ^
    -arch x64 -ext "%UI%" -culture en-US -loc installer\windows\en-US.wxl ^
    -d "GameExe=%GAME%" -d "ActionDll=%ROOT%\target\release\game_setup.dll" %MODULE_DEFINE% ^
    -d "UpdateExe=%ROOT%\target\release\desktop-updates.exe" -d "ReleaseVersion=%RELEASE_VERSION%" ^
    -d "Sleeve=%ART%\sleeve.bmp" -intermediateFolder "%ART%\multilingual" ^
    -cabcache "%ART%\cabinets" -pdbtype none -o "%ROOT%\out\TheBeatleBand.msi"
exit /b %errorlevel%
