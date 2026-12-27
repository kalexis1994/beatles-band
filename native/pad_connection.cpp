#include "cellPad.h"
#include "ps3emu/endian.h"
#include <cstring>
#include "input_bridge.h"

extern "C" {
extern uint8_t *vm_base;
s32 sdk_pad_peripheral_info(CellPadPeriphInfo *info);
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
