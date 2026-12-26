#include "rsx_live_draw.h"
#include "cellVideoOut.h"
#include "rsx_null_backend.h"
#include "input_bridge.h"
#include <cstdio>

extern "C" {
extern uint8_t* vm_base;
u32 cellGcmResolveLocated(int local, u32 offset);
u32 cellGcmResolveIO(u32 offset);
u32 cellGcmGetCurrentDisplayBufferId(void);
void band_draw_selector(u32 buffer);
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
    if (!rsx_live_draw_enabled() || rsx_null_backend_init(width, height, title) != 0)
        return -1;
    if (rsx_live_draw_init(rsx_null_backend_get_hwnd(), width, height, resolve_gpu_memory, nullptr) != 0)
        return -1;
    rsx_null_backend_suppress_present(1);
    if (!attach_desktop_controls(rsx_null_backend_get_hwnd())) return -1;
    std::fprintf(stderr, "[boot] RSX live draw active\n");
    return 0;
}

extern "C" void present_live_display() {
    const auto buffer = cellGcmGetCurrentDisplayBufferId();
    band_draw_selector(buffer);
    rsx_live_draw_present(buffer);
}
