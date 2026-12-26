// Exercise the Win32 ABI on a private hidden window and a synthetic guest packet.
#include "cellPad.h"
#include "control_art.h"
#include "input_bridge.h"
#include <cassert>
#include <cstring>
#include <initializer_list>

namespace {
uint8_t guest[512]{};
constexpr uintptr_t address = 128;
constexpr uintptr_t digital2 = 5 + 2 * CELL_PAD_BTN_OFFSET_DIGITAL2;
uint8_t length = CELL_PAD_LEN_CHANGE_PRESS_ON;
uint8_t physical = 0;
auto *packet = reinterpret_cast<CellPadData *>(address);
} // namespace

extern "C" {
uint8_t *vm_base = guest;
s32 sdk_pad_get_data(u32, CellPadData *) {
    std::memset(guest + address, 0, sizeof(CellPadData));
    guest[address + 3] = length;
    guest[address + digital2] = physical;
    return 0;
}
}

int main() {
    auto window = CreateWindowExW(0, L"STATIC", L"", WS_POPUP, 0, 0, 640, 360, nullptr, nullptr,
                                  GetModuleHandleW(nullptr), nullptr);
    assert(window && attach_desktop_controls(window));
    SendMessageW(window, WM_KEYDOWN, VK_ESCAPE, 0);
    SendMessageW(window, WM_KEYUP, VK_ESCAPE, 0);
    assert(IsWindow(window));
    length = 0;
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0);
    length = CELL_PAD_LEN_CHANGE_PRESS_ON;
    assert(cellPadGetData(1, packet) == 0 && guest[address + digital2] == 0);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0x20);
    assert(guest[address + 5 + 2 * CELL_PAD_BTN_OFFSET_PRESS_CIRCLE] == 255);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0);
    SendMessageW(window, WM_LBUTTONDOWN, MK_LBUTTON, 0);
    SendMessageW(window, WM_LBUTTONUP, 0, 0);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0x40);
    assert((band_guide_state() & 255) == 2);
    physical = 0x10;
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == physical);
    assert((band_guide_state() & 255) == 3);
    SendMessageW(window, WM_KEYDOWN, VK_RETURN, 0);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0x50);
    assert((band_guide_state() & 255) == 1);
    SendMessageW(window, WM_KILLFOCUS, 0, 0);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == physical);
    for (UINT dpi : {96u, 144u, 192u}) {
        auto cursor = make_arrow_cursor(dpi);
        ICONINFO icon{};
        assert(cursor && GetIconInfo(cursor, &icon));
        assert(!icon.fIcon && icon.xHotspot == icon.yHotspot);
        assert(icon.xHotspot == static_cast<DWORD>(MulDiv(4, MulDiv(40, dpi, 96), 64)));
        DeleteObject(icon.hbmColor);
        DeleteObject(icon.hbmMask);
        DestroyCursor(cursor);
    }
    DestroyWindow(window);
}
