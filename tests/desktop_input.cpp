// Exercise the Win32 ABI on a private hidden window and a synthetic guest packet.
#include "cellPad.h"
#include "control_art.h"
#include "gamepad_bridge.h"
#include "input_bridge.h"
#include "ps3emu/endian.h"
#include "scene_text_blend.h"
#include <cassert>
#include <cstring>
#include <d3dcompiler.h>
#include <initializer_list>
#include <vector>

#pragma comment(lib, "d3dcompiler.lib")

namespace {
uint8_t guest[512]{};
constexpr uintptr_t address = 128;
constexpr uintptr_t digital1 = 5 + 2 * CELL_PAD_BTN_OFFSET_DIGITAL1;
constexpr uintptr_t digital2 = 5 + 2 * CELL_PAD_BTN_OFFSET_DIGITAL2;
constexpr uintptr_t left_x = 5 + 2 * CELL_PAD_BTN_OFFSET_ANALOG_LEFT_X;
constexpr uintptr_t left_y = 5 + 2 * CELL_PAD_BTN_OFFSET_ANALOG_LEFT_Y;
uint8_t stick_y = 128;
uint8_t length = CELL_PAD_LEN_CHANGE_PRESS_ON;
uint8_t mode = 0x70 | (CELL_PAD_LEN_CHANGE_PRESS_ON / 2);
uint8_t physical = 0;
uint8_t desktop_keys = 0;
auto *packet = reinterpret_cast<CellPadData *>(address);
CellPadPeriphInfo peripheral{};

void check_desktop_instrument() {
    static_assert(address + sizeof(peripheral) <= sizeof(guest));
    auto *info = reinterpret_cast<CellPadPeriphInfo *>(address);
    assert(cellPadPeriphGetInfo(nullptr) == -1);
    peripheral.port_status[1] = ps3_bswap32(CELL_PAD_STATUS_CONNECTED);
    peripheral.port_status[2] = ps3_bswap32(CELL_PAD_STATUS_CONNECTED);
    peripheral.pclass_type[2] = ps3_bswap32(2);
    peripheral.pclass_profile[2] = ps3_bswap32(0xbf);
    for (auto status : {CELL_PAD_STATUS_DISCONNECTED, CELL_PAD_STATUS_CONNECTED}) {
        peripheral.port_status[0] = ps3_bswap32(status | CELL_PAD_STATUS_ASSIGN_CHANGES);
        for (auto type : {0u, 2u}) {
            peripheral.pclass_type[0] = ps3_bswap32(type);
            auto expected = peripheral;
            expected.pclass_type[1] = ps3_bswap32(1);
            expected.pclass_profile[1] = ps3_bswap32(0x7fff);
            if (status == CELL_PAD_STATUS_CONNECTED && type == CELL_PAD_PCLASS_TYPE_STANDARD) {
                expected.pclass_type[0] = ps3_bswap32(1);
                expected.pclass_profile[0] = ps3_bswap32(0x7fff);
            }
            assert(cellPadPeriphGetInfo(info) == 0);
            assert(std::memcmp(guest + address, &expected, sizeof(expected)) == 0);
        }
    }
}

void check_scene_blending() {
    static rsx_dispatch state{};
    auto &src = state.regs[0x314 / 4];
    auto &dst = state.regs[0x318 / 4];
    auto &op = state.regs[0x320 / 4];
    auto &remap = state.regs[0x1A10 / 4];
    dst = 0x10001;
    remap = 0xAAE4;
    // Both the subtractive idle font and additive focus font must produce
    // the same hover material without leaking state into later draws.
    for (bool focused : {false, true}) {
        src = focused ? 0x10302 : 0x10001;
        op = focused ? 0x80088006 : 0x8008800B;
        for (bool hover : {false, true}) {
            {
                SceneTextBlend blend(state);
                blend.apply(hover);
                assert(SceneTextBlend::active_highlight() == hover);
                assert(src == (hover ? 0x10302 : 0x10001));
                assert(dst == (hover ? 0x10303 : 0x10001));
                assert(op == (hover ? 0x80088006 : 0x8008800B));
                assert(remap == (hover ? 0x5601 : 0xAAE4));
            }
            assert(!SceneTextBlend::active_highlight());
            assert(src == (focused ? 0x10302 : 0x10001));
            assert(op == (focused ? 0x80088006 : 0x8008800B));
            assert(dst == 0x10001 && remap == 0xAAE4);
        }
    }
}

void check_font_shader(uint32_t profile) {
    std::vector<char> source(256 * 1024);
    const char program[] = "Texture2D rsx_tex[1]; SamplerState rsx_samp[1];"
                           "struct Input { float4 tc0 : TEXCOORD0; };"
                           "float4 main(Input input) : SV_TARGET {"
                           "return rsx_tex[0].Sample(rsx_samp[0], ((input.tc0).xyzw).xy);}";
    std::memcpy(source.data(), program, sizeof(program));
    assert(!band_vector_shader(profile, source.data(), sizeof(program)));
    assert(std::strcmp(source.data(), program) == 0);
    if (profile == 0) {
        assert(band_scene_highlight_shader(source.data(), source.size()));
        assert(std::strstr(source.data(), "smoothstep("));
    } else {
        assert(band_vector_shader(profile, source.data(), source.size()));
        assert(!std::strstr(source.data(), ".Sample("));
    }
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
int ppu_guest_call_ct_checked(uint32_t, uint32_t, uint64_t, uint64_t, uint64_t, uint64_t,
                              uint64_t, uint64_t, uint64_t, uint64_t, uint64_t *) {
    assert(false && "No guest callback is valid for the synthetic pad-only fixture");
    return 0;
}
s32 sdk_pad_peripheral_info(CellPadPeriphInfo *info) {
    if (!info)
        return -1;
    assert(reinterpret_cast<uintptr_t>(info) == address);
    std::memcpy(guest + address, &peripheral, sizeof(peripheral));
    return 0;
}
s32 sdk_pad_get_data(u32 port, CellPadData *) {
    std::memset(guest + address, 0, sizeof(CellPadData));
    guest[address + 3] = length;
    guest[address + 7] = mode;
    guest[address + left_x] = 128;
    guest[address + left_y] = stick_y;
    guest[address + digital2] = port == 1 ? physical : desktop_keys;
    return 0;
}
}

void check_fragment_bindings();

static void check_menu_stick() {
    constexpr auto down_pressure = 5 + 2 * CELL_PAD_BTN_OFFSET_PRESS_DOWN;
    stick_y = 255;
    assert(cellPadGetData(1, packet) == 0);
    assert(guest[address + digital1] == CELL_PAD_CTRL_DOWN);
    assert(guest[address + down_pressure] == 255 && guest[address + left_y] == 128);
    length = 0;
    stick_y = 128;
    assert(cellPadGetData(1, packet) == 0 && guest[address + digital1] == CELL_PAD_CTRL_DOWN);
    length = CELL_PAD_LEN_CHANGE_PRESS_ON;
    assert(cellPadGetData(1, packet) == 0 && guest[address + digital1] == 0);
    stick_y = 0;
    assert(cellPadGetData(2, packet) == 0 && guest[address + digital1] == 0);
    assert(guest[address + left_y] == 0); // A physical drum kit retains its axes.
    stick_y = 128;
}

static void check_held_buttons_between_samples(HWND window) {
    constexpr auto pressure = 5 + 2 * CELL_PAD_BTN_OFFSET_PRESS_CROSS;
    SendMessageW(window, WM_KEYDOWN, 'Z', 0);
    SendMessageW(window, WM_KEYDOWN, 'S', 0);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0x50);
    length = 0;
    SendMessageW(window, WM_KEYDOWN, 'S', 1LL << 30);
    SendMessageW(window, WM_KEYDOWN, VK_DOWN, 0);
    SendMessageW(window, WM_KEYUP, VK_DOWN, 0);
    for (int poll = 0; poll < 8; ++poll) {
        assert(cellPadGetData(1, packet) == 0 && guest[address + digital2] == physical);
        assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0x50);
        assert(guest[address + 3] == 0 && guest[address + pressure] == 255);
        assert(guest[address + digital1] == 0);
    }
    mode = 0;
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0);
    mode = 0x70 | (CELL_PAD_LEN_CHANGE_PRESS_ON / 2);
    length = CELL_PAD_LEN_CHANGE_PRESS_ON;
    SendMessageW(window, WM_KEYUP, 'S', 0);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0x40);
    assert(guest[address + digital1] == CELL_PAD_CTRL_DOWN);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital1] == 0);
    length = 0;
    SendMessageW(window, WM_KILLFOCUS, 0, 0);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0);
    length = CELL_PAD_LEN_CHANGE_PRESS_ON;
}

static void check_virtual_receivers(HWND window) {
    constexpr auto whammy = 5 + 2 * CELL_PAD_BTN_OFFSET_ANALOG_RIGHT_X;
    physical = desktop_keys = 0;
    peripheral.pclass_type[2] = 0;
    assert(SetEnvironmentVariableW(L"BAND_VIRTUAL_GUITARS", L"live,mustang"));
    band_start_gamepads();
    assert(band_read_gamepad(0).status == 1 && band_read_gamepad(1).status == 1);
    assert(cellPadPeriphGetInfo(reinterpret_cast<CellPadPeriphInfo *>(address)) == 0);
    CellPadPeriphInfo view{};
    std::memcpy(&view, guest + address, sizeof(view));
    for (int port : {1, 2}) {
        assert(ps3_bswap32(view.pclass_type[port]) == 1);
        assert(ps3_bswap32(view.pclass_profile[port]) == 0x7fff);
    }
    SendMessageW(window, WM_KEYDOWN, 'Q', 0);
    SendMessageW(window, WM_KEYDOWN, 'R', 0);
    SendMessageW(window, WM_KEYDOWN, 'X', 0);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0);
    assert(cellPadGetData(1, packet) == 0 && guest[address + digital2] == (CELL_PAD_CTRL_CROSS >> 8));
    assert(guest[address + whammy] == 255);
    assert(cellPadGetData(2, packet) == 0 && guest[address + digital2] == (CELL_PAD_CTRL_CIRCLE >> 8));
    SendMessageW(window, WM_KEYDOWN, 'A', 0);
    length = 0;
    assert(cellPadGetData(2, packet) == 0 && guest[address + digital1] == 0);
    length = CELL_PAD_LEN_CHANGE_PRESS_ON;
    assert(cellPadGetData(2, packet) == 0 && guest[address + digital1] == CELL_PAD_CTRL_DOWN);
    assert(cellPadGetData(2, packet) == 0 && guest[address + digital1] == 0);
    SendMessageW(window, WM_KILLFOCUS, 0, 0);
    for (int port : {1, 2}) {
        assert(cellPadGetData(port, packet) == 0 && guest[address + digital2] == 0);
        assert(guest[address + whammy] == 0);
    }
    band_stop_gamepads();

    assert(SetEnvironmentVariableW(L"BAND_VIRTUAL_GUITARS", L"rock-band,guitar-hero"));
    band_start_gamepads();
    assert(band_read_gamepad(0).status == 1 && band_read_gamepad(1).status == 1);
    assert(cellPadPeriphGetInfo(reinterpret_cast<CellPadPeriphInfo *>(address)) == 0);
    // Tilt, pickup, pedal and touch must never drive a menu or the desktop.
    for (auto key : {'6', '7', 'H', '9', 'A', '8', '0'})
        SendMessageW(window, WM_KEYDOWN, key, 0);
    constexpr auto pickup = 5 + 2 * CELL_PAD_BTN_OFFSET_ANALOG_RIGHT_Y;
    for (int poll = 0; poll < 4; ++poll) {
        for (int port : {0, 1, 2}) {
            assert(cellPadGetData(port, packet) == 0);
            assert(guest[address + digital1] == 0 && guest[address + digital2] == 0);
            assert(guest[address + pickup] == 0);
        }
    }
    for (int port : {1, 2}) {
        assert(cellPadGetData(port, packet) == 0 && guest[address + whammy] == 128);
        length = 0;
        assert(cellPadGetData(port, packet) == 0 && guest[address + whammy] == 128);
        length = CELL_PAD_LEN_CHANGE_PRESS_ON;
    }
    SendMessageW(window, WM_KILLFOCUS, 0, 0);
    band_stop_gamepads();
    assert(SetEnvironmentVariableW(L"BAND_VIRTUAL_GUITARS", nullptr));
}

int main() {
    check_fragment_bindings();
    SetEnvironmentVariableW(L"BAND_INSTRUMENT", nullptr);
    check_desktop_instrument();
    check_scene_blending();
    for (auto profile : {0u, 1u, 2u, 3u, 4u, 5u})
        check_font_shader(profile);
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
    assert(cellPadGetData(1, packet) == 0 && guest[address + digital2] == physical);
    assert(band_active_device() == 3);
    SendMessageW(window, WM_KEYDOWN, VK_RETURN, 0);
    assert(cellPadGetData(1, packet) == 0 && guest[address + digital2] == physical);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0x40);
    assert(band_active_device() == 1);
    SendMessageW(window, WM_KILLFOCUS, 0, 0);
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == 0);
    assert(cellPadGetData(1, packet) == 0 && guest[address + digital2] == physical);
    // A port-zero SDK keyboard packet must win over a held gamepad button.
    desktop_keys = 0x40;
    assert(cellPadGetData(0, packet) == 0 && guest[address + digital2] == desktop_keys);
    assert(cellPadGetData(1, packet) == 0 && guest[address + digital2] == physical);
    assert(band_active_device() == 1);
    desktop_keys = 0;
    check_held_buttons_between_samples(window);
    check_menu_stick();
    check_virtual_receivers(window);
    DesktopCursor fade;
    assert(fade.load(window, 96));
    HCURSOR previous = GetCursor();
    for (UINT step = visible_arrow; step > 0; --step) {
        fade.frame = step;
        assert(fade.apply() && GetCursor() == fade.frames[step]);
    }
    fade.frame = 0;
    assert(fade.apply() && !GetCursor());
    assert(fade.load(window, 144) && fade.frame == 0);
    fade.frame = visible_arrow;
    assert(fade.apply() && GetCursor() == fade.frames[visible_arrow]);
    SetCursor(previous);
    fade.release();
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
