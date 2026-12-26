#include "control_art.h"
#include "input_bridge.h"
#include <algorithm>

namespace {
HBITMAP rasterize(BYTE kind, int width, int height) {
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
    if (!band_render_bgra(kind, width, height, static_cast<uint8_t *>(pixels),
                          static_cast<size_t>(width) * height * 4)) {
        DeleteObject(bitmap);
        return nullptr;
    }
    return bitmap;
}
} // namespace

HCURSOR make_arrow_cursor(UINT dpi) {
    const int size = MulDiv(40, static_cast<int>(dpi), 96);
    auto color = rasterize(0, size, size);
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

void show_control_guide(HWND guide, const RECT &client, BYTE device) {
    const int width = std::clamp(MulDiv(client.right - client.left, 590, 1280), 300, 1180);
    const int height = MulDiv(width, 72, 590);
    POINT origin{(client.left + client.right - width) / 2, client.bottom - height - 16};
    SIZE size{width, height};
    auto bitmap = rasterize(device, width, height);
    if (!bitmap)
        return;
    auto context = CreateCompatibleDC(nullptr);
    if (context) {
        auto previous = SelectObject(context, bitmap);
        POINT source{};
        BLENDFUNCTION blend{AC_SRC_OVER, 0, 255, AC_SRC_ALPHA};
        if (UpdateLayeredWindow(guide, nullptr, &origin, &size, context, &source, 0, &blend,
                                ULW_ALPHA))
            ShowWindow(guide, SW_SHOWNOACTIVATE);
        SelectObject(context, previous);
        DeleteDC(context);
    }
    DeleteObject(bitmap);
}
