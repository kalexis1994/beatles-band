@echo off
setlocal
cd /d "%~dp0.." || exit /b 1
set "ROOT=%CD%"
set "WIXDIR=%ROOT%\local\wix5"
set "WIX=%WIXDIR%\wix.exe"
set "UI=%WIXDIR%\.wix\extensions\WixToolset.UI.wixext\5.0.2\wixext5\WixToolset.UI.wixext.dll"
set "ART=%ROOT%\build\installer"
set "GAME=%ROOT%\dist\TheBeatleBand.exe"
if not exist "%GAME%" (
    echo Build the optimized dist target first.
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
cargo build --locked --release --target-dir target -p game-setup --lib --bin setup-art || exit /b 1
target\release\setup-art.exe "%ART%" || exit /b 1
if not exist out mkdir out
call :package es-ES || exit /b 1
call :package en-US || exit /b 1
exit /b 0

:package
"%WIX%" build installer\windows\Package.wxs installer\windows\Dialogs.wxs ^
    -arch x64 -ext "%UI%" -culture %1 -loc installer\windows\%1.wxl ^
    -d "GameExe=%GAME%" -d "ActionDll=%ROOT%\target\release\game_setup.dll" ^
    -d "Sleeve=%ART%\sleeve.bmp" -intermediateFolder "%ART%\%1" ^
    -cabcache "%ART%\cabinets" -pdbtype none -o "%ROOT%\out\TheBeatleBand-%1.msi"
exit /b %errorlevel%
