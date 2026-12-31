#pragma once

// The mock only maps host memory. Use the real Vulkan adapter and Rust
// cache to verify the offsets consumed by a graphics command buffer.
typedef uint64_t VkDeviceSize;
enum { VK_BUFFER_USAGE_VERTEX_BUFFER_BIT = 1 };
typedef struct { void *ptr; int coherent; } TestMeshBuffer;
static struct {
    TestMeshBuffer mesh_buffer;
    void *mesh_cache;
    u64 flushes, mesh_fetches, mesh_reuse_bytes, mesh_vertex_bytes;
} s_eb;
static struct { int spare_busy, batch_in_flight, trace_batches; } s_vk;
static int s_eb_pending;
static int vk_create_host_buffer(TestMeshBuffer *out, u32 bytes, int usage);
static void vk_destroy_buffer(TestMeshBuffer *out) { *out = (TestMeshBuffer){0}; }
#define VK_LOG(...) ((void)0)
#include "vulkan_resident_meshes.h"

static int vk_create_host_buffer(TestMeshBuffer *out, u32 bytes, int usage) {
    static _Alignas(16) u8 mapped[BAND_VK_MESH_BYTES];
    assert(bytes == sizeof mapped && usage == VK_BUFFER_USAGE_VERTEX_BUFFER_BIT);
    *out = (TestMeshBuffer){mapped, 1};
    return 0;
}

static void compare_vulkan_vertices(const rsx_vertex_fetch_plan *plan, const rsx_vertex_ref *refs,
                                    const float *expected, u8 *position) {
    const u32 bytes = COUNT * plan->layout.stride;
    assert(!band_vk_fetch_mesh(plan, refs, COUNT));
    band_vk_open_vertex_storage();
    s_vk.trace_batches = 1;
    const u8 *first = band_vk_fetch_mesh(plan, refs, COUNT);
    assert(first && !memcmp(first, expected, bytes));
    VkDeviceSize offset;
    assert(band_vk_mesh_offset(first, bytes, &offset) && offset == BAND_VK_MESH_BYTES - bytes);
    assert(!band_vk_mesh_offset(first, bytes + 1, &offset));
    assert(!band_vk_mesh_offset(expected, bytes, &offset));
    assert(band_vk_fetch_mesh(plan, refs, COUNT) == first);
    assert(s_eb.mesh_reuse_bytes == bytes && s_eb.mesh_vertex_bytes == 2 * bytes);
    s_vk.spare_busy = 1;
    position[0] ^= 1;
    const u8 *changed = band_vk_fetch_mesh(plan, refs, COUNT);
    assert(changed && changed + bytes == first);
    assert(memcmp(changed, expected, bytes) && !memcmp(first, expected, bytes));
    position[0] ^= 1;
    s_vk.spare_busy = 0;
    assert(!band_vk_fetch_mesh(plan, refs, 95));
    band_close_meshes(s_eb.mesh_cache);
    memset(&s_eb, 0, sizeof s_eb);
}
