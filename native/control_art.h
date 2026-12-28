#pragma once
#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include <array>

constexpr UINT visible_arrow = 8;
HCURSOR make_arrow_cursor(UINT dpi, UINT frame = visible_arrow);

struct DesktopCursor {
    std::array<HCURSOR, visible_arrow + 1> frames{};
    UINT frame = visible_arrow;
    bool load(HWND owner, UINT dpi);
    void release();
    void refresh(HWND owner) const;
    bool apply() const;
};
