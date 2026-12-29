@echo off
setlocal
cd /d "%~dp0.." || exit /b 1
call tools\compile_game_module.cmd || exit /b 1
cargo run --locked --release -p startup-image --bin cache-game-module
exit /b %errorlevel%
