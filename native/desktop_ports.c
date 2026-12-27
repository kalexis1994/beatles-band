#define WIN32_LEAN_AND_MEAN
#include <Windows.h>

// GetTickCount64 can put consecutive 60 Hz frames in the same clock tick.
// Keep the SDK's 4 ms sampling interval on a finer monotonic time base.
static ULONGLONG pad_clock_ms(void) {
    LARGE_INTEGER ticks, frequency;
    QueryPerformanceFrequency(&frequency);
    QueryPerformanceCounter(&ticks);
    return (ULONGLONG)((ticks.QuadPart / frequency.QuadPart) * 1000 +
                       (ticks.QuadPart % frequency.QuadPart) * 1000 / frequency.QuadPart);
}

// PS3Recomp keeps its dynamically loaded XInput callbacks private. Compile
// the backend here so both callbacks can be bound before its initial poll.
// The SDK still owns connection changes, report freshness and serialization.
#define cellPadInit sdk_pad_init
#define cellPadGetData sdk_pad_get_data
#define cellPadPeriphGetInfo sdk_pad_peripheral_info
#define GetTickCount64() pad_clock_ms()
#include "cellPad.c"
#undef GetTickCount64
#undef cellPadInit

#if PAD_BACKEND_XINPUT
#include "gamepad_bridge.h"
// Saved once under the SDK's pad lock. The DLL stays loaded across pad restarts.
static pad_xi_get_state_fn host_read;
static pad_xi_set_state_fn host_vibrate;

static DWORD WINAPI read_controller(DWORD port, XINPUT_STATE *state) {
    // A missing physical device on zero selects the SDK's virtual desktop pad.
    if (port == 0) return ERROR_DEVICE_NOT_CONNECTED;
    const BandGamepadReport report = band_read_gamepad(port - 1);
    if (report.status < 0 && host_read) return host_read(port - 1, state);
    if (report.status <= 0) return ERROR_DEVICE_NOT_CONNECTED;
    state->Gamepad = (XINPUT_GAMEPAD){report.buttons, report.triggers[0], report.triggers[1],
                                     report.sticks[0], report.sticks[1],
                                     report.sticks[2], report.sticks[3]};
    return ERROR_SUCCESS;
}

static DWORD WINAPI vibrate_controller(DWORD port, XINPUT_VIBRATION *vibration) {
    if (port == 0) return ERROR_DEVICE_NOT_CONNECTED;
    const int status = band_rumble_gamepad(port - 1, vibration->wLeftMotorSpeed,
                                          vibration->wRightMotorSpeed);
    if (status < 0 && host_vibrate) return host_vibrate(port - 1, vibration);
    return status > 0 ? ERROR_SUCCESS : ERROR_DEVICE_NOT_CONNECTED;
}
#endif

s32 cellPadInit(u32 max_connect) {
#if PAD_BACKEND_XINPUT
    pad_lock();
    if (p_xi_get_state != read_controller) {
        pad_xinput_load();
        host_read = p_xi_get_state;
        host_vibrate = p_xi_set_state;
        p_xi_get_state = read_controller;
        p_xi_set_state = vibrate_controller;
    }
    pad_unlock();
#endif
    return sdk_pad_init(max_connect);
}
