#pragma once

extern int band_engine_transform(u32 method, const u8 *source, u32 count);

// The SDK has already handled semaphore packets. Only channel zero uses
// the engine's unbanked NV4097 registers. Preserve method ordering and
// the legacy side effects for everything outside the two upload windows.
static int band_draw_packet(rsx_state *state, u32 offset, u32 method, u32 count, u32 type) {
    if (!count || count > 0x7ff || offset > UINT32_MAX - 4 - count * 4 ||
        ((offset + 4) >> 20) != ((offset + count * 4) >> 20))
        return 0;
    const u32 address = gcm_io2ea(offset + 4);
    if (!address || (address & 3)) return 0;

    if (type == 0 && ((method >= 0xb80 && method < 0xc00) ||
                      (method >= 0x1efc && method < 0x1f80)) &&
        band_engine_transform(method, vm_base + address, count))
        return 1;

    const u32 end = offset + 4 + count * 4;
    for (u32 i = 0; i < count; ++i) {
        const u32 current = type == 0 ? method + i * 4 : method;
        const u32 value = vm_read32(address + i * 4);
        rsx_draw_engine_method(current, value);
        gcm_3d_method(state, current, value, 0, end);
    }
    return 1;
}
