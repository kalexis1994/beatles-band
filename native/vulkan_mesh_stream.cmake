# The draw engine resolves tiled memory itself. Only borrow a contiguous
# index stream when its complete range is readable through that resolver.
band_engine_site("static void dc_fetch(const rsx_vertex_layout_plan* layout, int allow_remap)" [=[
#include "vulkan_mesh_stream.h"
static void dc_fetch(const rsx_vertex_layout_plan* layout, int allow_remap)]=])
band_engine_site("    if (dc.n_idx && dc.fetch_ok) {" [=[
    rsx_vertex_ref fetch_bounds[2];
    int prepared = 0;
    if (dc.n_idx && dc.fetch_ok) {]=])
band_engine_site("        for (u32 b = 0; b < dc.n_idx && dc.fetch_ok; b++) {" [=[
        prepared = allow_remap && band_read_index_stream(
            band_vk_index_bytes, &ia, base_index, restart_en ? restart_val : UINT32_MAX, fetch_bounds);
        for (u32 b = 0; !prepared && b < dc.n_idx && dc.fetch_ok; b++) {]=])
band_engine_site("    dc.n_source_refs = dc.n_refs;"
    "    if (!prepared) dc.n_source_refs = dc.n_refs;")
band_engine_site("    if (allow_remap && dc.n_refs > 1) {"
    "    if (!prepared && allow_remap && dc.n_refs > 1 && (dc.n_idx || dc.n_arr != 1)) {")
band_engine_site("    rsx_vertex_fetch_plan_prepare(&dc.fetch_plan, dc.refs, dc.n_refs);" [=[
    if (prepared && band_plain_fetch(&dc.fetch_plan))
        rsx_vertex_fetch_plan_prepare(&dc.fetch_plan, fetch_bounds, 2);
    else
        rsx_vertex_fetch_plan_prepare(&dc.fetch_plan, dc.refs, dc.n_refs);]=])

# The Vulkan backend consumes the indices synchronously. A remapped list
# already has the required order, unlike strips, fans or quadrilaterals.
band_engine_site([=[    if (indexed) {
        if (!dc_reserve_indices(n_draw)) return;]=] [=[    const u32 *draw_indices = indexed ? band_vk_triangle_indices(prim, n_draw) : NULL;
    if (indexed && !draw_indices) {
        if (!dc_reserve_indices(n_draw)) return;
        draw_indices = g.indices;]=])
band_engine_site("               indexed ? g.indices : NULL, indexed ? n_draw : 0);"
    "               draw_indices, indexed ? n_draw : 0);")
