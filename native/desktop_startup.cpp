#include <windows.h>
#include <cstdio>
#include <cstdlib>
#include <io.h>
#include "gamepad_bridge.h"

extern "C" bool band_prepare_module(unsigned (*attach)(const wchar_t *, const wchar_t *), void (*show_error)(const wchar_t *));
extern "C" unsigned band_attach_game(const wchar_t *, const wchar_t *);

int band_run_game(int argc, char **argv);
extern "C" bool band_prepare_desktop(int (*set_variable)(const wchar_t *, const wchar_t *),
                                     void (*show_error)(const wchar_t *));

static void show_startup_error(const wchar_t *message) {
    MessageBoxW(nullptr, message, L"The Beatle Band", MB_ICONERROR | MB_OK);
}

static int run_with_gamepads(int argc, char **argv) {
    if (!band_prepare_module(band_attach_game, show_startup_error))
        return EXIT_FAILURE;
    // Publish before creating any worker. A guest PUT store can then wake
    // the command reader immediately, even between vertical blanks.
    if (!std::getenv("PS3RECOMP_GCM_PPU_PUT_KICK"))
        _putenv_s("PS3RECOMP_GCM_PPU_PUT_KICK", "1");
    band_start_gamepads();
    const int result = band_run_game(argc, argv);
    band_stop_gamepads();
    return result;
}

int main(int argc, char **argv) {
    // boot-check passes --disc and owns the working directory and logs.
    if (argc > 1)
        return run_with_gamepads(argc, argv);
    if (!band_prepare_desktop(_wputenv_s, show_startup_error))
        return EXIT_FAILURE;
    // Explorer launches the GUI without a console. Keep the latest diagnostics
    // in the play directory, preserving any explicit stderr redirection.
    const HANDLE error_output = GetStdHandle(STD_ERROR_HANDLE);
    if (!error_output || error_output == INVALID_HANDLE_VALUE || _fileno(stderr) < 0) {
        FILE *log = nullptr;
        // A failed freopen closes stderr. The first CRT flush would then
        // terminate the game. Never pass the log handle to child processes.
        if (freopen_s(&log, "last-run.log", "wN", stderr) != 0 &&
            freopen_s(&log, "NUL", "wN", stderr) != 0)
            return EXIT_FAILURE;
        std::setvbuf(log, nullptr, _IONBF, 0);
    }
    char mounted[] = "--disc";
    char *arguments[] = {argv[0], mounted, nullptr};
    return run_with_gamepads(2, arguments);
}
