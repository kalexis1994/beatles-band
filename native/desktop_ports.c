// PS3Recomp keeps its dynamically loaded XInput callbacks private. Compile
// the backend here so both callbacks can be bound before its initial poll.
// The SDK still owns connection changes, report freshness and serialization.
#define cellPadInit sdk_pad_init
#define cellPadGetData sdk_pad_get_data
#define cellPadPeriphGetInfo sdk_pad_peripheral_info
#include "cellPad.c"
#undef cellPadInit

#if PAD_BACKEND_XINPUT
// Saved once under the SDK's pad lock. The DLL stays loaded across pad restarts.
static pad_xi_get_state_fn host_read;
static pad_xi_set_state_fn host_vibrate;

static DWORD WINAPI read_controller(DWORD port, XINPUT_STATE *state) {
    // A missing physical device on zero selects the SDK's virtual desktop pad.
    return port == 0 ? ERROR_DEVICE_NOT_CONNECTED : host_read(port - 1, state);
}

static DWORD WINAPI vibrate_controller(DWORD port, XINPUT_VIBRATION *vibration) {
    return port == 0 ? ERROR_DEVICE_NOT_CONNECTED : host_vibrate(port - 1, vibration);
}
#endif

s32 cellPadInit(u32 max_connect) {
#if PAD_BACKEND_XINPUT
    pad_lock();
    if (!host_read && pad_xinput_load()) {
        host_read = p_xi_get_state;
        host_vibrate = p_xi_set_state;
        p_xi_get_state = read_controller;
        p_xi_set_state = vibrate_controller;
    }
    pad_unlock();
#endif
    return sdk_pad_init(max_connect);
}
