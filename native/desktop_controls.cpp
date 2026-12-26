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
    HCURSOR cursor{};
    bool keyboard{};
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
    ui.cursor = make_arrow_cursor(GetDpiForWindow(ui.owner));
    std::fprintf(stderr, "[controls] arrow=%d\n", !!ui.cursor);
    return true;
}
