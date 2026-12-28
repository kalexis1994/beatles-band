#include <windows.h>
#include <cstdio>
#include <cstdlib>
#include "gamepad_bridge.h"

int band_run_game(int argc, char **argv);
extern "C" bool band_prepare_desktop(int (*set_variable)(const wchar_t *, const wchar_t *),
                                     void (*show_error)(const wchar_t *));

static void show_startup_error(const wchar_t *message) {
    MessageBoxW(nullptr, message, L"The Beatles: Rock Band", MB_ICONERROR | MB_OK);
}

static int run_with_gamepads(int argc, char **argv) {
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
    // boot-check passes the ELF explicitly and owns the working directory and logs.
    if (argc > 1)
        return run_with_gamepads(argc, argv);
    if (!band_prepare_desktop(_wputenv_s, show_startup_error))
        return EXIT_FAILURE;
    // Explorer launches the GUI without a console. Keep the latest diagnostics
    // in the play directory, preserving any explicit stderr redirection.
    const HANDLE error_output = GetStdHandle(STD_ERROR_HANDLE);
    if (!error_output || error_output == INVALID_HANDLE_VALUE) {
        FILE *log = nullptr;
        if (freopen_s(&log, "last-run.log", "w", stderr) == 0)
            std::setvbuf(log, nullptr, _IONBF, 0);
    }
    char *elf = std::getenv("BAND_ELF");
    if (!elf)
        return EXIT_FAILURE;
    char *arguments[] = {argv[0], elf, nullptr};
    return run_with_gamepads(2, arguments);
}
