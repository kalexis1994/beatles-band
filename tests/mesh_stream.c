// Compare the renderer adapter with the SDK reference remap for the same
// big-endian index data, including a change at an unchanged guest address.
#include <assert.h>
#include <string.h>
#include "rsx_vertex_compact.h"

enum { CORNERS = 768 };
static struct {
    struct { u32 first, count; } idx[3];
    u32 n_arr, n_idx, n_cuts, n_refs, cap_refs, n_source_refs;
    int refs_remapped;
    rsx_vertex_remap ref_remap;
    rsx_vertex_ref *refs;
} dc;
static u8 bytes[2 * CORNERS];
static const u8 *guest_ptr(u32 location, u32 offset, u32 count) {
    return location == 0 && offset <= sizeof bytes && count <= sizeof bytes - offset
        ? bytes + offset : NULL;
}
static const u8 *eng_fetch_ptr(void *user, u32 location, u32 offset, u32 count) {
    assert(!user);
    return location == RSX_LOCATION_MAIN ? guest_ptr(0, offset, count) : NULL;
}
#include "vulkan_mesh_stream.h"
#include "vertex_remap.h"

static void test_first_draw_growth(void) {
    enum { COUNT = 64344 };
    static rsx_vertex_ref vertices[COUNT];
    rsx_vertex_remap remap = {0};
    u32 unique = 0;
    assert(band_vertex_remap(&remap, vertices, 0, &unique) && !unique);
    for (u32 count = CORNERS; ; count = COUNT) {
        for (u32 i = 0; i < count; ++i)
            vertices[i] = (rsx_vertex_ref){i % 29073, 9};
        assert(band_vertex_remap(&remap, vertices, count, &unique));
        assert(!remap.slot_capacity && remap.occurrence_capacity >= count);
        assert(unique == (count < 29073 ? count : 29073));
        for (u32 i = 0; i < count; ++i)
            assert(remap.occurrence_to_unique[i] == i % 29073);
        if (count == COUNT) break;
    }
    vertices[0] = (rsx_vertex_ref){70000, 9};
    vertices[2] = vertices[0];
    assert(band_vertex_remap(&remap, vertices, 3, &unique));
    assert(remap.slot_capacity && unique == 2 && remap.occurrence_to_unique[2] == 0);
    rsx_vertex_remap_destroy(&remap);
}

void test_mesh_stream(void) {
    test_first_draw_growth();
    rsx_vertex_ref endpoints[2];
    rsx_vertex_fetch_plan plan = {0};
    plan.layout.count = 1;
    assert(band_plain_fetch(&plan));
    plan.attr[0].desc.frequency = 2;
    assert(!band_plain_fetch(&plan));
    plan.attr[0].desc.frequency = 1;
    plan.divider_mask = 1;
    assert(!band_plain_fetch(&plan));
    rsx_vertex_ref refs[CORNERS], expected[CORNERS];
    u32 map[CORNERS];
    dc.refs = refs;
    dc.ref_remap.occurrence_to_unique = map;
    dc.ref_remap.occurrence_capacity = dc.cap_refs = CORNERS;
    dc.n_idx = 3;
    for (u32 i = 0; i < 3; ++i) {
        dc.idx[i].first = i * 256;
        dc.idx[i].count = 256;
    }
    const rsx_dsp_index_array array = {0};
    for (u32 pass = 0; pass < 3; ++pass) {
        for (u32 i = 0; i < CORNERS; ++i) {
            u32 id = (i * 313) % 450;
            if (pass == 2 && i == 512) id = 65535;
            expected[i] = (rsx_vertex_ref){id, 9};
            bytes[i*2] = (u8)(id >> 8);
            bytes[i*2+1] = (u8)id;
        }
        rsx_vertex_remap reference = {0};
        u32 unique = 0;
        assert(rsx_vertex_remap_build(&reference, expected, CORNERS, &unique));
        assert(band_read_index_stream(guest_ptr, &array, 9, UINT32_MAX, endpoints));
        assert(endpoints[0].vertex_id == 9 && endpoints[1].vertex_id == (pass == 2 ? 65544 : 458));
        assert(!endpoints[0].base_index && !endpoints[1].base_index);
        assert(dc.n_source_refs == CORNERS && dc.n_refs == unique && dc.refs_remapped);
        assert(!memcmp(refs, expected, unique * sizeof(*refs)));
        assert(!memcmp(map, reference.occurrence_to_unique, sizeof map));
        const rsx_dsp_index_array main_indices = {.location = 1};
        dc.n_source_refs = dc.n_refs = dc.refs_remapped = 0;
        assert(!band_read_index_stream(band_vk_index_bytes, &array, 9, UINT32_MAX, endpoints));
        assert(band_read_index_stream(band_vk_index_bytes, &main_indices, 9, UINT32_MAX, endpoints));
        assert(!memcmp(refs, expected, unique * sizeof(*refs)));
        assert(band_vk_triangle_indices(RSX_PRIMITIVE_TRIANGLES, CORNERS) == map);
        assert(!memcmp(map, reference.occurrence_to_unique, sizeof map));
        assert(!band_vk_triangle_indices(RSX_PRIMITIVE_TRIANGLE_STRIP, CORNERS));
        assert(!band_vk_triangle_indices(RSX_PRIMITIVE_TRIANGLES, CORNERS + 1));
        dc.n_cuts = 1;
        assert(!band_vk_triangle_indices(RSX_PRIMITIVE_TRIANGLES, CORNERS));
        dc.n_cuts = 0;
        rsx_vertex_remap_destroy(&reference);
        dc.n_source_refs = dc.n_refs = dc.refs_remapped = 0;
    }
    assert(!band_read_index_stream(guest_ptr, &array, 9, 65535, endpoints));
    assert(!band_read_index_stream(guest_ptr, &(rsx_dsp_index_array){.is_u32=1}, 9, UINT32_MAX, endpoints));
    assert(!band_read_index_stream(guest_ptr, &(rsx_dsp_index_array){.offset=2}, 9, UINT32_MAX, endpoints));
    dc.cap_refs--;
    assert(!band_read_index_stream(guest_ptr, &array, 9, UINT32_MAX, endpoints));
    dc.cap_refs++;
    dc.idx[2].first++;
    assert(!band_read_index_stream(guest_ptr, &array, 9, UINT32_MAX, endpoints));
    assert(!dc.n_source_refs && !dc.n_refs);
}
