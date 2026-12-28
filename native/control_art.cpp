#include "control_art.h"
#include "input_bridge.h"

namespace {
HBITMAP rasterize(int width, int height, UINT frame) {
    BITMAPINFO info{};
    auto &header = info.bmiHeader;
    header.biSize = sizeof(header);
    header.biWidth = width;
    header.biHeight = -height;
    header.biPlanes = 1;
    header.biBitCount = 32;
    header.biCompression = BI_RGB;
    void *pixels = nullptr;
    auto bitmap = CreateDIBSection(nullptr, &info, DIB_RGB_COLORS, &pixels, nullptr, 0);
    if (!bitmap)
        return nullptr;
    if (!band_cursor_bgra(width, height, static_cast<uint8_t *>(pixels),
                          static_cast<size_t>(width) * height * 4, frame)) {
        DeleteObject(bitmap);
        return nullptr;
    }
    return bitmap;
}
} // namespace

HCURSOR make_arrow_cursor(UINT dpi, UINT frame) {
    const int size = MulDiv(40, static_cast<int>(dpi), 96);
    auto color = rasterize(size, size, frame);
    if (!color)
        return nullptr;
    auto mask = CreateBitmap(size, size, 1, 1, nullptr);
    ICONINFO icon{FALSE, static_cast<DWORD>(MulDiv(4, size, 64)),
                  static_cast<DWORD>(MulDiv(4, size, 64)), mask, color};
    auto cursor = mask ? CreateIconIndirect(&icon) : nullptr;
    if (mask)
        DeleteObject(mask);
    DeleteObject(color);
    return cursor;
}

bool DesktopCursor::load(HWND owner, UINT dpi) {
    DesktopCursor replacement;
    for (UINT i = 1; i <= visible_arrow; ++i) {
        replacement.frames[i] = make_arrow_cursor(dpi, i);
        if (!replacement.frames[i]) {
            replacement.release();
            return false;
        }
    }
    frames.swap(replacement.frames);
    refresh(owner);
    replacement.release();
    return true;
}

void DesktopCursor::release() {
    for (auto &cursor : frames) {
        if (cursor) DestroyCursor(cursor);
        cursor = nullptr;
    }
}

bool DesktopCursor::apply() const {
    if (!frames[visible_arrow] || frame > visible_arrow) return false;
    SetCursor(frames[frame]); // Frame zero is the hidden Win32 cursor.
    return true;
}

void DesktopCursor::refresh(HWND owner) const {
    // A stationary pointer receives no WM_SETCURSOR during a transition.
    // Never change another window's pointer or a non-client resize cursor.
    POINT point{};
    RECT client{};
    if (GetCursorPos(&point) && WindowFromPoint(point) == owner &&
        ScreenToClient(owner, &point) && GetClientRect(owner, &client) &&
        PtInRect(&client, point)) apply();
}
