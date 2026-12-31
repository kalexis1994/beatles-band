// Differential test against PS3Recomp's scalar NV4097 implementation.
#include <assert.h>
#include <string.h>
#include "transform_upload.h"

static rsx_dispatch reference, batched;
static u8 packet[33 * 4 + 1];

static void compare_upload(u32 method, u32 count, u32 base, int supported) {
    const u32 cursor = method < 0xc00 ? 0x1e9c : 0x1efc;
    rsx_dispatch_method(&reference, cursor, base);
    rsx_dispatch_method(&batched, cursor, base);
    u32 values[33];
    for (u32 i = 0; i < count; ++i) {
        values[i] = !i && method == 0x1efc ? base : 0x81234567u ^ (i * 4099 + method);
        for (u32 j = 0; j < 4; ++j)
            packet[1 + i * 4 + j] = (u8)(values[i] >> (24 - j * 8));
    }
    assert(band_dispatch_transform(&batched, method, packet + 1, count) == supported);
    if (supported)
        for (u32 i = 0; i < count; ++i)
            rsx_dispatch_method(&reference, method + i * 4, values[i]);
    assert(!memcmp(&reference, &batched, sizeof reference));
}

void test_transform_upload(void) {
    rsx_dispatch_init(&reference, NULL);
    rsx_dispatch_init(&batched, NULL);
    for (u32 i = 0; i < 32; ++i) {
        compare_upload(0xb80 + 4 * i, 32 - i, 23, 1);
        compare_upload(0x1f00 + 4 * i, 32 - i, 504, 1);
    }
    compare_upload(0x1efc, 33, 504, 1);
    compare_upload(0x1efc, 33, 505, 0);
    compare_upload(0x1f00, 4, 511, 1);
    compare_upload(0xb80, 32, 536, 1);
    compare_upload(0xb80, 32, 537, 0);
    compare_upload(0xbfc, 2, 1, 0);
    compare_upload(0x1f7c, 2, 1, 0);
    compare_upload(0x1f00, 1, UINT32_MAX, 0);
    assert(!band_dispatch_transform(&batched, 0xb80, NULL, 1));
}
