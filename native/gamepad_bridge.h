#pragma once
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

// Host slots are zero based. Status -1 requests XInput fallback for the
// whole backend, 0 means unavailable and 1 means a successful operation.
typedef struct BandGamepadReport {
    int32_t status;
    uint16_t buttons;
    uint8_t triggers[2];
    int16_t sticks[4];
} BandGamepadReport;
#ifndef __cplusplus
_Static_assert(sizeof(BandGamepadReport) == 16, "Gamepad report ABI mismatch");
#endif

void band_start_gamepads(void);
void band_stop_gamepads(void);
BandGamepadReport band_read_gamepad(uint32_t slot);
int32_t band_rumble_gamepad(uint32_t slot, uint16_t low, uint16_t high);

#ifdef __cplusplus
}
#endif
