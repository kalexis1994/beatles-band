#include "control_art.h"
#include "input_bridge.h"

namespace {
HBITMAP rasterize(int width, int height) {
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
                          static_cast<size_t>(width) * height * 4)) {
        DeleteObject(bitmap);
        return nullptr;
    }
    return bitmap;
}
} // namespace

HCURSOR make_arrow_cursor(UINT dpi) {
    const int size = MulDiv(40, static_cast<int>(dpi), 96);
    auto color = rasterize(size, size);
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
