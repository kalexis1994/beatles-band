#include "cellVideoOut.h"
#include "rsx_vulkan_backend.h"

// The SDK template requests 720p. Match the guest mode used by the desktop port.
int band_initialize_vulkan_display(u32 width, u32 height, const char *title) {
    (void)width;
    (void)height;
    cellVideoOut_set_resolution(CELL_VIDEO_OUT_RESOLUTION_1080);
    return rsx_vulkan_backend_init(1920, 1080, title);
}
