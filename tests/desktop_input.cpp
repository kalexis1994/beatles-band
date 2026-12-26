// Exercise the Win32 ABI on a private hidden window and a synthetic guest packet.
#include "cellPad.h"
#include "control_art.h"
#include "input_bridge.h"
#include <cassert>
#include <cstring>
#include <d3dcompiler.h>
#include <initializer_list>
#include <vector>

#pragma comment(lib, "d3dcompiler.lib")

namespace {
uint8_t guest[512]{};
constexpr uintptr_t address = 128;
constexpr uintptr_t digital2 = 5 + 2 * CELL_PAD_BTN_OFFSET_DIGITAL2;
uint8_t length = CELL_PAD_LEN_CHANGE_PRESS_ON;
uint8_t physical = 0;
auto *packet = reinterpret_cast<CellPadData *>(address);

void check_vector_shader(uint32_t profile) {
    std::vector<char> source(256 * 1024);
    const char program[] = "struct Input { float4 tc0 : TEXCOORD0; };"
                           "float4 main(Input input) : SV_TARGET {"
                           "return rsx_tex[0].Sample(rsx_samp[0], ((input.tc0).xyzw).xy);}";
    std::memcpy(source.data(), program, sizeof(program));
    assert(!band_vector_shader(profile, source.data(), sizeof(program)));
    assert(std::strcmp(source.data(), program) == 0);
    assert(band_vector_shader(profile, source.data(), source.size()));
    assert(!std::strstr(source.data(), ".Sample("));
    ID3DBlob *shader = nullptr;
    ID3DBlob *messages = nullptr;
    const auto result = D3DCompile(source.data(), std::strlen(source.data()), "glyph", nullptr,
                                   nullptr, "main", "ps_5_0", 0, 0, &shader, &messages);
    if (messages) {
        OutputDebugStringA(static_cast<const char *>(messages->GetBufferPointer()));
        messages->Release();
    }
    assert(SUCCEEDED(result) && shader);
    shader->Release();
}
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
    for (auto profile : {1u, 2u, 3u})
        check_vector_shader(profile);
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
    // No published menu means even a complete left click must stay inert.
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0);
    SendMessageW(window, WM_RBUTTONDOWN, MK_RBUTTON, 0);
    assert(GetCapture() != window);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0);
    SendMessageW(window, WM_RBUTTONUP, 0, 0);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0);
    assert(band_active_device() == 1);
    SendMessageW(window, WM_MBUTTONDOWN, MK_MBUTTON, 0);
    SendMessageW(window, WM_MBUTTONUP, 0, 0);
    assert(cellPadGetData(0, packet) == 0);
    assert(guest[address + 5 + 2 * CELL_PAD_BTN_OFFSET_DIGITAL1] == 8);
    assert(band_active_device() == 2);
    SendMessageW(window, WM_KEYDOWN, VK_ESCAPE, 0);
    SendMessageW(window, WM_KEYUP, VK_ESCAPE, 0);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0x20);
    assert(band_active_device() == 1);
    physical = 0x10;
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == physical);
    assert(band_active_device() == 3);
    SendMessageW(window, WM_KEYDOWN, VK_RETURN, 0);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0x50);
    assert(band_active_device() == 1);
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
