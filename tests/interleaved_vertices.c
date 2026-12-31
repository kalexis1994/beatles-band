// Compare each specialized layout against the SDK batch decoder, including
// all four padding components, NaN payloads and the original reference order.
#include <assert.h>
#include <string.h>
#include "interleaved_vertices.h"

enum { COUNT = 128 };
enum { VERT_BUFFER_SIZE = COUNT * 16 * 32 };
static struct {
    void *resident_meshes;
    u32 vb_used, resident_bytes;
    u8 vb_mapped[VERT_BUFFER_SIZE];
} g;
static struct {
    rsx_vertex_fetch_plan fetch_plan;
    const rsx_vertex_ref *refs;
    u32 n_refs, refs_remapped;
    u8 *compact_verts;
    BandVertexRange resident;
} dc;
#include "resident_meshes.h"
#include "vulkan_vertex_fixture.h"

static void compare_uploads(const rsx_vertex_fetch_plan *plan, const rsx_vertex_ref *refs,
                            const float *expected, float *scratch) {
    const u32 bytes = COUNT * plan->layout.stride;
    dc.fetch_plan = *plan;
    dc.refs = refs;
    dc.n_refs = COUNT;
    dc.refs_remapped = 1;
    dc.compact_verts = (u8 *)scratch;
    g.resident_meshes = band_open_meshes();
    g.resident_bytes = 0;
    g.vb_used = VERT_BUFFER_SIZE - bytes + 1;
    assert(!band_fetch_mesh() && !g.resident_bytes);
    g.vb_used = VERT_BUFFER_SIZE - bytes;
    assert(band_fetch_mesh());
    const BandVertexRange first = dc.resident;
    assert(first.offset == VERT_BUFFER_SIZE - bytes && first.bytes == bytes);
    assert(g.vb_used + g.resident_bytes == VERT_BUFFER_SIZE && !memcmp(expected, g.vb_mapped + first.offset, bytes));
    memset(scratch, 0, bytes);
    dc.resident = (BandVertexRange){0};
    assert(band_fetch_mesh());
    assert(dc.resident.offset == first.offset && dc.resident.fingerprint == first.fingerprint);
    assert(g.vb_used + g.resident_bytes == VERT_BUFFER_SIZE && scratch[3] == 0.0f);
    band_retire_vertices();
    assert(!g.vb_used && g.resident_bytes == bytes);
    memset(g.vb_mapped, 0x11, first.offset);
    assert(band_fetch_mesh());
    assert(dc.resident.offset == first.offset && scratch[3] == 0.0f);
    assert(!memcmp(expected, g.vb_mapped + first.offset, bytes));
    g.resident_bytes = VERT_BUFFER_SIZE / 2;
    band_retire_vertices();
    assert(!g.vb_used && !g.resident_bytes);
    dc.resident = (BandVertexRange){0};
    assert(band_fetch_mesh());
    assert(dc.resident.offset == first.offset && g.resident_bytes == bytes && !g.vb_used);
    assert(!memcmp(expected, g.vb_mapped + dc.resident.offset, bytes));
    assert(!memcmp(expected, scratch, bytes));
    band_close_meshes(g.resident_meshes);
    g.resident_meshes = NULL;
}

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
    assert(band_fetch_interleaved(&plan, refs, COUNT, (u8 *)actual, NULL, NULL));
    assert(memcmp(expected, actual, COUNT * plan.layout.stride) == 0);
    compare_uploads(&plan, refs, expected, actual);
    compare_vulkan_vertices(&plan, refs, expected, stream[0]);
    plan.attr[0].desc.frequency = 2;
    assert(!band_fetch_interleaved(&plan, refs, COUNT, (u8 *)actual, NULL, NULL));
    plan.attr[0].desc.frequency = 0;
    plan.attr[0].stable_base = NULL;
    assert(!band_fetch_interleaved(&plan, refs, COUNT, (u8 *)actual, NULL, NULL));
}

void test_mesh_stream(void);
void test_transform_upload(void);
int main(void) {
    test_transform_upload();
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
