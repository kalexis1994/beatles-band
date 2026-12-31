#pragma once
#include "interleaved_vertices.h"

extern void *band_vk_open_meshes(u32 capacity);
extern u32 band_vk_mesh_boundary(void *cache, u32 bytes, u64 recording, bool idle);

#define BAND_VK_MESH_BYTES (32u << 20)

static void band_vk_open_vertex_storage(void) {
    if (vk_create_host_buffer(&s_eb.mesh_buffer, BAND_VK_MESH_BYTES, VK_BUFFER_USAGE_VERTEX_BUFFER_BIT) ||
        !s_eb.mesh_buffer.coherent) {
        vk_destroy_buffer(&s_eb.mesh_buffer);
        return;
    }
    s_eb.mesh_cache = band_vk_open_meshes(BAND_VK_MESH_BYTES);
}

// The engine fetches and submits one draw at a time. Only the next fetch
// can reclaim a full allocation. The buffer survives command slot rotation.
const u8 *band_vk_fetch_mesh(const rsx_vertex_fetch_plan *plan, const rsx_vertex_ref *refs, u32 count) {
    if (!s_eb.mesh_cache || count < 96 || count > 65536 || !plan->attr[0].stable_base ||
        plan->attr[0].stride != 36 || plan->attr[0].stable_last - plan->attr[0].stable_first >= 2u * count ||
        !plan->layout.stride || plan->layout.stride > 16u * 16u)
        return NULL;
    const u32 bytes = count * plan->layout.stride;
    const bool idle = !s_eb_pending && !s_vk.spare_busy && !s_vk.batch_in_flight;
    const u32 boundary = band_vk_mesh_boundary(s_eb.mesh_cache, bytes, s_eb.flushes, idle);
    if (boundary < bytes || boundary > BAND_VK_MESH_BYTES) return NULL;
    BandVertexRange range = {0, boundary, boundary};
    u8 *base = (u8 *)s_eb.mesh_buffer.ptr;
    if (!band_fetch_interleaved(plan, refs, count, base + (boundary - bytes), s_eb.mesh_cache, &range))
        return NULL;
    if (range.bytes != bytes || range.offset > BAND_VK_MESH_BYTES - bytes ||
        range.offset < boundary - bytes) return NULL;
    if (s_vk.trace_batches) {
        s_eb.mesh_reuse_bytes += range.offset >= boundary ? bytes : 0;
        s_eb.mesh_vertex_bytes += bytes;
        if (++s_eb.mesh_fetches % 4096 == 0)
            VK_LOG("resident vertices: %llu reused of %llu bytes\n",
                   s_eb.mesh_reuse_bytes, s_eb.mesh_vertex_bytes);
    }
    return base + range.offset;
}

// Use the pointer passed to this draw, including for a shortened vertex
// list. Other engine paths may supply ordinary CPU vertex storage.
static bool band_vk_mesh_offset(const void *vertices, VkDeviceSize bytes, VkDeviceSize *offset) {
    if (!s_eb.mesh_cache || bytes > BAND_VK_MESH_BYTES) return false;
    const uintptr_t start = (uintptr_t)vertices - (uintptr_t)s_eb.mesh_buffer.ptr;
    if (start > BAND_VK_MESH_BYTES - bytes) return false;
    *offset = start;
    return true;
}
