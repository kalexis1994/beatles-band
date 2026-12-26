#include "control_art.h"
#include "input_bridge.h"
#include <commctrl.h>
#include <cstdio>
#include <cstdlib>
#include <initializer_list>

namespace {
// The template creates and pumps exactly one window on the frame-clock thread.
struct DesktopControls {
    HWND owner{};
    HWND guide{};
    HCURSOR cursor{};
    RECT last_bounds{};
    uint32_t last_state{};
    ULONGLONG visible_until{};
    bool pinned{};
    bool keyboard{};
    bool original_pad{};
};
thread_local DesktopControls controls;

LRESULT CALLBACK handle_controls(HWND window, UINT message, WPARAM key, LPARAM value, UINT_PTR,
                                 DWORD_PTR) {
    auto &ui = controls;
    switch (message) {
    case WM_SETCURSOR:
        if (LOWORD(value) == HTCLIENT && ui.cursor) {
            SetCursor(ui.cursor);
            return TRUE;
        }
        break;
    case WM_DPICHANGED: {
        auto cursor = make_arrow_cursor(HIWORD(key));
        if (cursor) {
            SetCursor(cursor);
            if (ui.cursor)
                DestroyCursor(ui.cursor);
            ui.cursor = cursor;
        }
        break;
    }
    case WM_KEYDOWN:
    case WM_KEYUP:
        if (!ui.keyboard)
            break;
        if (key == VK_F1) {
            if (message == WM_KEYDOWN && !(value & (1LL << 30))) {
                ui.pinned = !ui.pinned;
                ui.visible_until = 0;
            }
            return 0;
        }
        band_control_event(static_cast<uint16_t>(key), message == WM_KEYDOWN);
        if (key == VK_ESCAPE)
            return 0;
        break;
    case WM_LBUTTONDOWN:
    case WM_LBUTTONUP:
    case WM_RBUTTONDOWN:
    case WM_RBUTTONUP:
    case WM_MBUTTONDOWN:
    case WM_MBUTTONUP: {
        const bool down =
            message == WM_LBUTTONDOWN || message == WM_RBUTTONDOWN || message == WM_MBUTTONDOWN;
        if (down)
            SetCapture(window);
        const auto button = message <= WM_LBUTTONUP   ? VK_LBUTTON
                            : message <= WM_RBUTTONUP ? VK_RBUTTON
                                                      : VK_MBUTTON;
        band_control_event(button, down);
        if (!down && !(key & (MK_LBUTTON | MK_RBUTTON | MK_MBUTTON)))
            ReleaseCapture();
        return 0;
    }
    case WM_MOUSEWHEEL:
        if (GetForegroundWindow() == window)
            band_scroll(GET_WHEEL_DELTA_WPARAM(key));
        return 0;
    case WM_CAPTURECHANGED:
        for (auto button : {VK_LBUTTON, VK_RBUTTON, VK_MBUTTON})
            band_control_event(button, false);
        break;
    case WM_KILLFOCUS:
        band_clear_controls();
        break;
    case WM_NCDESTROY:
        band_clear_controls();
        if (ui.cursor)
            DestroyCursor(ui.cursor);
        ui = {};
        RemoveWindowSubclass(window, handle_controls, 1);
        break;
    }
    return DefSubclassProc(window, message, key, value);
}
} // namespace

bool attach_desktop_controls(void *window) {
    auto &ui = controls;
    ui.owner = static_cast<HWND>(window);
    if (!SetWindowSubclass(ui.owner, handle_controls, 1, 0))
        return false;
    ui.keyboard = !std::getenv("BAND_NO_KEYBOARD");
    ui.original_pad = std::getenv("BAND_ORIGINAL_PAD") != nullptr;
    ui.cursor = make_arrow_cursor(GetDpiForWindow(ui.owner));
    ui.guide = CreateWindowExW(
        WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_LAYERED, L"STATIC", L"",
        WS_POPUP, 0, 0, 0, 0, ui.owner, nullptr, GetModuleHandleW(nullptr), nullptr);
    std::fprintf(stderr, "[controls] arrow=%d guide=%d\n", !!ui.cursor, !!ui.guide);
    return true;
}

void update_control_guide() {
    auto &ui = controls;
    if (!ui.guide)
        return;
    const auto state = band_guide_state();
    const auto device = static_cast<BYTE>(state);
    const bool changed = state != ui.last_state;
    if (changed) {
        ui.last_state = state;
        if (state >> 8)
            ui.visible_until = GetTickCount64() + 2800;
    }
    if ((!ui.pinned && GetTickCount64() >= ui.visible_until) || (device == 3 && ui.original_pad) ||
        GetForegroundWindow() != ui.owner || IsIconic(ui.owner)) {
        if (IsWindowVisible(ui.guide))
            ShowWindow(ui.guide, SW_HIDE);
        return;
    }
    RECT bounds{};
    GetClientRect(ui.owner, &bounds);
    MapWindowPoints(ui.owner, nullptr, reinterpret_cast<POINT *>(&bounds), 2);
    if (changed || !IsWindowVisible(ui.guide) || !EqualRect(&bounds, &ui.last_bounds)) {
        show_control_guide(ui.guide, bounds, device);
        ui.last_bounds = bounds;
    }
}
