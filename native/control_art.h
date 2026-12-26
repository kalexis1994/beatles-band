#pragma once
#define WIN32_LEAN_AND_MEAN
#include <windows.h>

HCURSOR make_arrow_cursor(UINT dpi);
void show_control_guide(HWND guide, const RECT &client, BYTE device);
