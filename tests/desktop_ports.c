// Exercise the real SDK initialization and polling path without hardware.
// The private callback slots are visible only in this test translation unit.
#include "../native/desktop_ports.c"
#include <assert.h>

static int use_sdl;
BandGamepadReport band_read_gamepad(uint32_t slot) {
    if (!use_sdl) return (BandGamepadReport){.status = -1};
    if (slot != 1) return (BandGamepadReport){0};
    return (BandGamepadReport){1, XINPUT_GAMEPAD_X, {127, 255}, {1, -2, 3, -4}};
}

int32_t band_rumble_gamepad(uint32_t slot, uint16_t low, uint16_t high) {
    if (!use_sdl) return -1;
    assert(low == 100 && high == 0);
    return slot == 1;
}

uint8_t *vm_base;
u32 cellGcm_flip_request_count(void) { return 0; }

// Polling host state never writes guest memory.
uint32_t g_ww_lo, g_ww_hi;
int g_resv_store_active;
void ps3_ww_report_inline(uint32_t address, uint64_t value, int width) { abort(); }
void ppu_resv_break_store(uint64_t address) { abort(); }
void spu_lockline_lock(void) { abort(); }
void spu_lockline_unlock(void) { abort(); }
void spu_coh_notify_write(uint32_t address) { abort(); }

static DWORD WINAPI sample_controller(DWORD slot, XINPUT_STATE *state) {
    assert(slot < 3);
    if (slot == 1) return ERROR_DEVICE_NOT_CONNECTED;
    state->Gamepad.wButtons = slot == 0 ? XINPUT_GAMEPAD_A : XINPUT_GAMEPAD_B;
    return ERROR_SUCCESS;
}

static DWORD WINAPI sample_vibration(DWORD slot, XINPUT_VIBRATION *vibration) {
    assert(vibration->wLeftMotorSpeed == 100);
    return slot;
}

int main(void) {
    _putenv_s("PAD_NO_KEYBOARD", "1");
    s_xi_tried = 1;
    p_xi_get_state = sample_controller;
    p_xi_set_state = sample_vibration;
    assert(cellPadInit(7) == CELL_OK);
    assert(!s_host_state[0].connected && s_host_state[0].buttons == 0);
    assert(s_host_state[1].connected && s_host_state[1].buttons == CELL_PAD_CTRL_CROSS);
    assert(!s_host_state[2].connected);
    assert(s_host_state[3].connected && s_host_state[3].buttons == CELL_PAD_CTRL_CIRCLE);
    XINPUT_VIBRATION vibration = {100, 0};
    assert(p_xi_set_state(0, &vibration) == ERROR_DEVICE_NOT_CONNECTED);
    assert(p_xi_set_state(1, &vibration) == 0);
    assert(p_xi_set_state(3, &vibration) == 2);
    assert(cellPadEnd() == CELL_OK);
    assert(cellPadInit(7) == CELL_OK);
    XINPUT_STATE state = {0};
    assert(p_xi_get_state(1, &state) == ERROR_SUCCESS);
    assert(state.Gamepad.wButtons == XINPUT_GAMEPAD_A);
    use_sdl = 1;
    assert(p_xi_get_state(1, &state) == ERROR_DEVICE_NOT_CONNECTED);
    assert(p_xi_get_state(2, &state) == ERROR_SUCCESS);
    assert(state.Gamepad.wButtons == XINPUT_GAMEPAD_X);
    assert(state.Gamepad.bLeftTrigger == 127 && state.Gamepad.bRightTrigger == 255);
    assert(state.Gamepad.sThumbLY == -2 && state.Gamepad.sThumbRX == 3);
    assert(p_xi_set_state(2, &vibration) == ERROR_SUCCESS);
    assert(p_xi_set_state(1, &vibration) == ERROR_DEVICE_NOT_CONNECTED);
    assert(cellPadEnd() == CELL_OK);
    return 0;
}
