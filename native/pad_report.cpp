#include "cellPad.h"
#include "input_bridge.h"
#include "ppu_ui_call.h"

extern "C" {
extern uint8_t *vm_base;
s32 sdk_pad_get_data(u32 port, CellPadData *data);
}

// The SDK has already written the full CellPadData at this guest address.
extern "C" s32 cellPadGetData(u32 port, CellPadData *data) {
    const auto result = sdk_pad_get_data(port, data);
    const auto address = reinterpret_cast<uintptr_t>(data);
    if (result != 0 || !vm_base || !address || address > UINT32_MAX - sizeof(CellPadData))
        return result;
    auto *report = vm_base + address;
    const auto length = report[3];
    // PS3 button words are big-endian. The low byte of each word carries the bits.
    const auto low_byte = [report](int index) -> uint8_t & { return report[5 + index * 2]; };
    // The game reads the payload even on a drain read. The SDK still writes
    // the mode and word count there, but leaves disconnected ports blank.
    const auto mode = low_byte(1);
    const bool fresh = length != 0;
    if (!fresh && (mode & 0xf0) != 0x70)
        return result;
    const auto payload_words = fresh ? length : 2 * (mode & 0x0f);
    if (payload_words < CELL_PAD_LEN_CHANGE_DEFAULT)
        return result;
    auto &digital1 = low_byte(CELL_PAD_BTN_OFFSET_DIGITAL1);
    auto &digital2 = low_byte(CELL_PAD_BTN_OFFSET_DIGITAL2);
    const uint16_t physical = static_cast<uint16_t>(digital1 | (digital2 << 8));
    auto &left_x = low_byte(CELL_PAD_BTN_OFFSET_ANALOG_LEFT_X);
    auto &left_y = low_byte(CELL_PAD_BTN_OFFSET_ANALOG_LEFT_Y);
    const auto routed = band_route_pad(port, physical, left_x, left_y, fresh, vm_base, call_guest);
    const auto merged = routed.buttons;
    if (routed.center_left)
        left_x = left_y = 128;
    if (routed.digital_only) {
        for (int axis = CELL_PAD_BTN_OFFSET_ANALOG_RIGHT_X; axis <= CELL_PAD_BTN_OFFSET_ANALOG_LEFT_Y;
             ++axis)
            low_byte(axis) = 128;
    } else if (routed.override_right_x || routed.override_right_y) {
        if (routed.override_right_x)
            low_byte(CELL_PAD_BTN_OFFSET_ANALOG_RIGHT_X) = routed.right_x;
        if (routed.override_right_y)
            low_byte(CELL_PAD_BTN_OFFSET_ANALOG_RIGHT_Y) = routed.right_y;
    } else if (merged == physical) {
        return result;
    }
    digital1 = static_cast<uint8_t>(merged);
    digital2 = static_cast<uint8_t>(merged >> 8);
    if (payload_words >= CELL_PAD_LEN_CHANGE_PRESS_ON) {
        constexpr uint16_t pressure_buttons[] = {
            CELL_PAD_CTRL_RIGHT,    CELL_PAD_CTRL_LEFT,   CELL_PAD_CTRL_UP,    CELL_PAD_CTRL_DOWN,
            CELL_PAD_CTRL_TRIANGLE, CELL_PAD_CTRL_CIRCLE, CELL_PAD_CTRL_CROSS, CELL_PAD_CTRL_SQUARE,
            CELL_PAD_CTRL_L1,       CELL_PAD_CTRL_R1,     CELL_PAD_CTRL_L2,    CELL_PAD_CTRL_R2};
        int index = CELL_PAD_BTN_OFFSET_PRESS_RIGHT;
        for (const auto button : pressure_buttons) {
            if (routed.digital_only || ((merged ^ physical) & button))
                low_byte(index) = (merged & button) ? 255 : 0;
            ++index;
        }
    }
    return result;
}
