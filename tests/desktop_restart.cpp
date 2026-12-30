// Exercise the real Windows desktop entry point without loading a game module.
#include <windows.h>
#include <cstdio>
#include <io.h>
#include "gamepad_bridge.h"

extern "C" bool band_prepare_desktop(int (*)(const wchar_t *, const wchar_t *),
                                     void (*)(const wchar_t *)) {
    // A previous process may still own the log when Windows restarts the GUI.
    if (!SetStdHandle(STD_ERROR_HANDLE, nullptr))
        return false;
    HANDLE held = CreateFileW(L"last-run.log", GENERIC_WRITE, 0, nullptr, CREATE_NEW,
                              FILE_ATTRIBUTE_TEMPORARY | FILE_FLAG_DELETE_ON_CLOSE, nullptr);
    return held != INVALID_HANDLE_VALUE;
}

extern "C" bool band_prepare_module(unsigned (*)(const wchar_t *, const wchar_t *),
                                   void (*)(const wchar_t *)) { return true; }
extern "C" unsigned band_attach_game(const wchar_t *, const wchar_t *) { return 0; }
void band_start_gamepads() {}
void band_stop_gamepads() {}

int band_run_game(int, char **) {
    if (_fileno(stderr) < 0)
        return 2;
    return std::fprintf(stderr, "Restart probe\n") < 0 || std::fflush(stderr) != 0;
}
