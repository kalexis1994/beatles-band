// Compare each specialized layout against the SDK batch decoder, including
// all four padding components, NaN payloads and the original reference order.
#include <assert.h>
#include <string.h>
#include "interleaved_vertices.h"

enum { COUNT = 128 };
static u8 stream[COUNT][36];
static const u8 *resolve(void *user, u32 location, u32 offset, u32 bytes) {
    (void)user;
    return !location && offset <= sizeof stream && bytes <= sizeof stream - offset
        ? (const u8 *)stream + offset : NULL;
}

static void compare_layout(u32 mask) {
    const u32 fields[][4] = {
        {0, 0, 2, 3}, {1, 24, 6, 1}, {2, 16, 6, 1}, {3, 24, 4, 4},
        {7, 28, 5, 4}, {8, 12, 3, 2}, {14, 20, 6, 1}
    };
    rsx_vertex_fetch_plan plan = {0};
    rsx_vertex_layout_plan_init(&plan.layout, mask);
    plan.guest_ptr = resolve;
    for (unsigned i = 0; i < sizeof fields / sizeof *fields; ++i) {
        const u32 *f = fields[i];
        rsx_vertex_fetch_attr *a = &plan.attr[f[0]];
        a->desc.type = f[2];
        a->desc.size = f[3];
        a->desc.stride = a->stride = 36;
        a->desc.offset = f[1];
        a->stable_base = &stream[0][f[1]];
        a->stable_last = COUNT - 1;
    }
    rsx_vertex_ref refs[COUNT];
    for (unsigned i = 0; i < COUNT; ++i)
        refs[i] = (rsx_vertex_ref){(i * 73) % COUNT, 0};
    float expected[COUNT * 16 * 4], actual[COUNT * 16 * 4];
    assert(rsx_vertex_fetch_many(&plan, refs, COUNT, (u8 *)expected));
    assert(band_fetch_interleaved(&plan, refs, COUNT, (u8 *)actual));
    assert(memcmp(expected, actual, COUNT * plan.layout.stride) == 0);
    plan.attr[0].desc.frequency = 2;
    assert(!band_fetch_interleaved(&plan, refs, COUNT, (u8 *)actual));
    plan.attr[0].desc.frequency = 0;
    plan.attr[0].stable_base = NULL;
    assert(!band_fetch_interleaved(&plan, refs, COUNT, (u8 *)actual));
}

void test_mesh_stream(void);
int main(void) {
    test_mesh_stream();
    u32 value = 17;
    for (unsigned i = 0; i < sizeof stream; ++i) {
        value = value * 1664525u + 1013904223u;
        ((u8 *)stream)[i] = (u8)(value >> 24);
    }
    const u32 masks[] = {16775, 16653, 261, 269, 387, 391, 257, 265, 135, 13};
    for (unsigned i = 0; i < sizeof masks / sizeof *masks; ++i)
        compare_layout(masks[i]);
    return 0;
}
