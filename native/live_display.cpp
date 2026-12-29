#include "rsx_live_draw.h"
#include "cellVideoOut.h"
#include "rsx_null_backend.h"
#include "input_bridge.h"
#include <cstdio>
#include <windows.h>

extern "C" {
extern uint8_t* vm_base;
u32 cellGcmResolveLocated(int local, u32 offset);
u32 cellGcmResolveIO(u32 offset);
u32 cellGcmGetCurrentDisplayBufferId(void);
void band_present_clock(u32 buffer);
bool band_take_update_restart();
void ps3_host_quit(const char *reason);
struct BandStartupWindow { uint32_t width, height, fullscreen; };
static_assert(sizeof(BandStartupWindow) == 12);
BandStartupWindow band_startup_window();
int band_size_window(HWND, uint32_t, uint32_t, uint32_t);
}

// Before the first DXGI present, the frame thread owns the window and can
// display a CPU bitmap without requiring another pipeline or a GPU fence.
extern "C" void band_present_startup(const u8 *pixels, u32 width, u32 height) {
    const auto window = static_cast<HWND>(rsx_null_backend_get_hwnd());
    if (!window) return;
    ValidateRect(window, nullptr);
    if (rsx_null_backend_pump_messages() != 0) {
        ps3_host_quit("window closed during graphics preparation");
        return;
    }
    RECT client{};
    if (!GetClientRect(window, &client) || IsIconic(window)) return;
    HDC target = GetDC(window);
    if (!target) return;
    BITMAPINFO bitmap{};
    bitmap.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bitmap.bmiHeader.biWidth = static_cast<LONG>(width);
    bitmap.bmiHeader.biHeight = -static_cast<LONG>(height);
    bitmap.bmiHeader.biPlanes = 1;
    bitmap.bmiHeader.biBitCount = 32;
    bitmap.bmiHeader.biCompression = BI_RGB;
    StretchDIBits(target, 0, 0, client.right, client.bottom, 0, 0, width, height,
                  pixels, &bitmap, DIB_RGB_COLORS, SRCCOPY);
    ReleaseDC(window, target);
}

// Bink's planar textures live in mapped main memory. The render targets use VRAM.
static const u8* resolve_gpu_memory(void*, u32 location, u32 offset, u32 size) {
    if (!vm_base || location > 1) return nullptr;
    const u32 address = location == 0 ? cellGcmResolveLocated(1, offset) : cellGcmResolveIO(offset);
    if ((location == 0 && address < offset) || !address || address == UINT32_MAX ||
        uint64_t(address) + size > (1ull << 32))
        return nullptr;
    return vm_base + address;
}

extern "C" int initialize_live_display(u32, u32, const char* title) {
    constexpr u32 width = 1920, height = 1080;
    cellVideoOut_set_resolution(CELL_VIDEO_OUT_RESOLUTION_1080);
    if (!rsx_live_draw_enabled()) return -1;
    const auto output = band_startup_window();
    if (rsx_null_backend_init(output.width, output.height, title) != 0)
        return -1;
    const auto window = static_cast<HWND>(rsx_null_backend_get_hwnd());
    const int applied = band_size_window(window, output.width, output.height, output.fullscreen);
    RECT client{};
    GetClientRect(window, &client);
    std::fprintf(stderr, "[display] startup=%ux%u fullscreen=%u client=%ldx%ld applied=%d\n",
                 output.width, output.height, output.fullscreen, client.right, client.bottom, applied);
    ShowWindow(window, SW_SHOW);
    // Guest surfaces retain their logical grid regardless of desktop resolution.
    if (rsx_live_draw_init(window, width, height, resolve_gpu_memory, nullptr) != 0)
        return -1;
    rsx_null_backend_suppress_present(1);
    if (!attach_desktop_controls(rsx_null_backend_get_hwnd())) return -1;
    std::fprintf(stderr, "[boot] RSX live draw active\n");
    return 0;
}

extern "C" void present_live_display() {
    if (band_take_update_restart()) {
        ps3_host_quit("install verified update");
        return;
    }
    sync_desktop_cursor();
    sync_input_pane(rsx_null_backend_get_hwnd());
    band_present_clock(cellGcmGetCurrentDisplayBufferId());
}
