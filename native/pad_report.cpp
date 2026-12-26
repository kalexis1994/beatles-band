#include "cellPad.h"
#include "ps3emu/endian.h"
#include <cstring>
#include "input_bridge.h"
#include "ppu_ui_call.h"

extern "C" {
extern uint8_t *vm_base;
s32 sdk_pad_peripheral_info(CellPadPeriphInfo *info);
s32 sdk_pad_get_data(u32 port, CellPadData *data);
}

// Preserve the SDK's topology, connection changes and nonstandard devices.
// The PS3 ABI passes a guest address even for a typed pointer.
extern "C" s32 cellPadPeriphGetInfo(CellPadPeriphInfo *info) {
    const auto result = sdk_pad_peripheral_info(info);
    const auto address = reinterpret_cast<uintptr_t>(info);
    if (result != 0 || !vm_base || !address || address > UINT32_MAX - sizeof(*info))
        return result;
    auto *packet = vm_base + address;
    CellPadPeriphInfo view{};
    std::memcpy(&view, packet, sizeof(view));
    for (u32 port = 0; port < CELL_PAD_MAX_PORT_NUM; ++port) {
        const bool connected = ps3_bswap32(view.port_status[port]) & CELL_PAD_STATUS_CONNECTED;
        const auto type = ps3_bswap32(view.pclass_type[port]);
        const auto profile = band_pad_connection(port, connected, type);
        if (connected && type == CELL_PAD_PCLASS_TYPE_STANDARD && profile.type != type) {
            view.pclass_type[port] = ps3_bswap32(profile.type);
            view.pclass_profile[port] = ps3_bswap32(profile.profile);
        }
    }
    std::memcpy(packet, &view, sizeof(view));
    return result;
}

// Only route fresh, successfully serialized packets.
// The SDK has already written the full CellPadData at this guest address.
extern "C" s32 cellPadGetData(u32 port, CellPadData *data) {
    const auto result = sdk_pad_get_data(port, data);
    const auto address = reinterpret_cast<uintptr_t>(data);
    if (result != 0 || !vm_base || !address || address > UINT32_MAX - sizeof(CellPadData))
        return result;
    auto *report = vm_base + address;
    const auto length = report[3];
    if (length < CELL_PAD_LEN_CHANGE_DEFAULT)
        return result;
    // PS3 button words are big-endian. The low byte of each word carries the bits.
    const auto low_byte = [report](int index) -> uint8_t & { return report[5 + index * 2]; };
    auto &digital1 = low_byte(CELL_PAD_BTN_OFFSET_DIGITAL1);
    auto &digital2 = low_byte(CELL_PAD_BTN_OFFSET_DIGITAL2);
    const uint16_t physical = static_cast<uint16_t>(digital1 | (digital2 << 8));
    const auto routed = port == 0 ? ControllerReport{band_pad_report(physical, vm_base, call_guest), 0}
                                  : band_controller_buttons(port, physical, vm_base, call_guest);
    const auto merged = routed.buttons;
    if (routed.digital_only) {
        for (int axis = CELL_PAD_BTN_OFFSET_ANALOG_RIGHT_X; axis <= CELL_PAD_BTN_OFFSET_ANALOG_LEFT_Y;
             ++axis)
            low_byte(axis) = 128;
    } else if (merged == physical) {
        return result;
    }
    digital1 = static_cast<uint8_t>(merged);
    digital2 = static_cast<uint8_t>(merged >> 8);
    if (length >= CELL_PAD_LEN_CHANGE_PRESS_ON) {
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
