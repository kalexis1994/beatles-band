// Win32 and DXGI calls only. Never change the monitor's global display mode.
#include <windows.h>
#include <dxgi1_6.h>
#include <wrl/client.h>
#include <cstdint>

extern "C" uint32_t band_hdr_monitor(IDXGISwapChain3 *swap, float *peak_nits) {
    Microsoft::WRL::ComPtr<IDXGIOutput> output;
    Microsoft::WRL::ComPtr<IDXGIOutput6> extended;
    DXGI_OUTPUT_DESC1 desc{};
    const bool active = SUCCEEDED(swap->GetContainingOutput(&output)) &&
           SUCCEEDED(output.As(&extended)) && SUCCEEDED(extended->GetDesc1(&desc)) &&
           desc.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
    *peak_nits = desc.MaxLuminance;
    return active;
}

extern "C" int band_size_window(HWND window, uint32_t width, uint32_t height, uint32_t fullscreen) {
    MONITORINFO monitor{sizeof(monitor)};
    if (!GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &monitor)) return 0;
    const auto old = GetWindowLongPtrW(window, GWL_STYLE);
    const auto style = (old & ~(WS_OVERLAPPEDWINDOW | WS_POPUP | WS_MAXIMIZE)) |
                       (fullscreen ? WS_POPUP : WS_OVERLAPPEDWINDOW);
    RECT target = monitor.rcMonitor;
    if (!fullscreen) {
        RECT frame{0, 0, LONG(width), LONG(height)};
        if (!AdjustWindowRect(&frame, DWORD(style), FALSE)) return 0;
        const RECT work = monitor.rcWork;
        const LONG w = min(frame.right - frame.left, work.right - work.left);
        const LONG h = min(frame.bottom - frame.top, work.bottom - work.top);
        target.left = (work.left + work.right - w) / 2;
        target.top = (work.top + work.bottom - h) / 2;
        target.right = target.left + w;
        target.bottom = target.top + h;
    }
    if (!SetWindowLongPtrW(window, GWL_STYLE, style)) return 0;
    if (SetWindowPos(window, nullptr, target.left, target.top, target.right - target.left,
                     target.bottom - target.top, SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE)) return 1;
    SetWindowLongPtrW(window, GWL_STYLE, old);
    return 0;
}
