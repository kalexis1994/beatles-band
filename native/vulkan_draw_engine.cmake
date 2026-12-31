# Adapt the Vulkan draw engine at build time without editing SDK sources.
set(engine_source "${PS3RECOMP_DIR}/libs/video/rsx_draw_engine.c")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${engine_source}")
file(READ "${engine_source}" engine_code)
function(band_engine_site before after)
    string(FIND "${engine_code}" "${before}" first)
    string(FIND "${engine_code}" "${before}" last REVERSE)
    if(first EQUAL -1 OR NOT first EQUAL last)
        message(FATAL_ERROR "Review RSX engine site: ${before}")
    endif()
    string(REPLACE "${before}" "${after}" code "${engine_code}")
    set(engine_code "${code}" PARENT_SCOPE)
endfunction()

# Keep the same FIFO register banks as Live Draw. The game's NV4097 is on
# subchannel zero. GCM dispatches 2D transfers separately, but also forwards
# them to this engine. Dropping bits 13..15 makes NV3089's output point a
# write to NV4097's blend enable, typically disabling it on every other flip.
band_engine_site([=[    u32 m = (method >= 0xE000u) ? (method & 0xFFFCu) : (method & 0x1FFCu);]=]
    [=[    /* This title uses separate register banks for NV4097 and GCM transfers. */
    #define BAND_FIFO_REGISTER(word) ((word) & 0xFFFCu)
    _Static_assert(BAND_FIFO_REGISTER(0x0310u) == M_BLEND_ENABLE, "3D blend register");
    _Static_assert(BAND_FIFO_REGISTER(0xC310u) == 0xC310u, "2D output point alias");
    _Static_assert(BAND_FIFO_REGISTER(0xC314u) != M_BLEND_SFACTOR, "2D output size alias");
    _Static_assert(BAND_FIFO_REGISTER(0xE920u) == 0xE920u, "Driver flip register");
    const u32 m = BAND_FIFO_REGISTER(method);
    #undef BAND_FIFO_REGISTER]=])

# The FIFO and host clock can notify the SDK of the same completed scanout.
# The SDK's single-present switch covers FIFO presents, but not a pair of
# host notifications (counter change followed by pending-flag consumption).
band_engine_site("static void eng_present(u32 buffer_id)"
    "#include \"presentation.h\"\nstatic void eng_present(u32 buffer_id)")
band_engine_site("    g.surfaces[target].last_use = g.frames;\n    if (getenv(\"PS3RECOMP_METAL_FRAME_DUMP\") && g.frames % 120 == 0)"
    [=[    BandPresentation scanout = {
        g.surfaces[target].color_serial, g.frames, s_eng_flip_serial, buffer_id
    };
    if (band_is_repeat(scanout)) return;
    g.surfaces[target].last_use = g.frames;
    if (getenv("PS3RECOMP_METAL_FRAME_DUMP") && g.frames % 120 == 0)]=])
band_engine_site("    g.frames++;" [=[    scanout.frame = ++g.frames;
    band_record_present(scanout);]=])
# Keep the SDK conversion, tiling and reservation paths for every rectangle.
band_engine_site([=[    g.be->submit_and_wait(g.be->user, RSX_BE_FLUSH_GUEST_REFERENCE);
    g.be->readback(g.be->user, s->handle, x, y, n, h, rows, n * bpp);]=] [=[
    extern int band_vk_read_tiles(u64, u32, u32, u32, u32, u32, void*);
    if (bpp != 4 || !band_vk_read_tiles(s->color_serial, s->handle, x, y, n, h, rows)) {
        g.be->submit_and_wait(g.be->user, RSX_BE_FLUSH_GUEST_REFERENCE);
        g.be->readback(g.be->user, s->handle, x, y, n, h, rows, n * bpp);
    }]=])

# Vulkan refreshes its converted image in command order. The draw engine
# still owns the conversion and releases it on resize or shutdown.
band_engine_site("        if (z->conv) g.be->texture_release(g.be->user, z->conv);\n        z->conv = tex;"
    "        if (z->conv && z->conv != tex) g.be->texture_release(g.be->user, z->conv);\n        z->conv = tex;")

# Resolve the material synchronously while Vulkan writes this draw's descriptors.
band_engine_site("static void eng_get_texture(u32 unit, rsx_dsp_texture* out)"
    "#include \"material_filter.h\"\nstatic void eng_get_texture(u32 unit, rsx_dsp_texture* out)")
string(APPEND engine_code [=[

#include "engine_color_copy.h"

u64 band_vulkan_material_key(u64 key, u32 unit) {
    if (unit >= RSX_BE_MAX_TEXTURES) return key;
    rsx_dsp_texture texture;
    eng_get_texture(unit, &texture);
    extern u32 band_vulkan_anisotropy(void);
    return band_filter_key(key, &texture, band_vulkan_anisotropy());
}
]=])

include("${CMAKE_CURRENT_LIST_DIR}/vulkan_fragment.cmake")

# The controller font shares a guest fragment program with ordinary text.
# Select the device before the pipeline lookup, then translate on a miss.
band_engine_site("static void eng_get_texture(u32 unit, rsx_dsp_texture* out)"
    "#include \"controller_font.h\"\nstatic void eng_get_texture(u32 unit, rsx_dsp_texture* out)")
band_engine_site("    const u32 sampled_units = fixed ? 0 : rsx_fp_texture_units(fp_uc, fp_size);" [=[
    BandVkFragment scratch = {0};
    BandVkFragment *fragment = fixed ? &scratch :
        band_vk_analyze_fragment(g.fragments, fp_uc, fp_size, &scratch);
    const u32 sampled_units = fragment->sampled;
    u64 band_profile = 0;
    if (sampled_units & 1u) {
        rsx_dsp_texture font;
        eng_get_texture(0, &font);
        if (band_font_candidate(&font)) {
            const u8 *source = eng_guest_ptr(NULL, font.location, font.offset, BAND_FONT_BYTES);
            band_profile = band_controller_profile(source, BAND_FONT_BYTES);
        }
    }]=])
band_engine_site("        key = rsx_fp_structural_hash(fp_uc, fp_size, key);" [=[
        if (band_profile) key = (key ^ (0x42414e4400ull ^ band_profile)) * 0x100000001b3ull;
        key = band_vk_fragment_hash(fragment, fp_uc, fp_size, key);]=])
band_engine_site("    if (vi > 0 && fi > 0)\n        handle = g.be->pipeline_create" [=[
    if (vi > 0 && fi > 0 && band_profile) {
        const bool replaced = band_vector_shader(band_profile, s_ps_hlsl, sizeof s_ps_hlsl);
        fprintf(stderr, "[glyphs] profile=%llu vector=%d\n", (unsigned long long)band_profile, replaced);
    }
    if (vi > 0 && fi > 0)
        handle = g.be->pipeline_create]=])

# The optional mapped slice lasts through draw submission. Keep the SDK's
# scratch buffer separately owned for immediate and unsupported layouts.
band_engine_site("    u64 verts_cap;" "    u64 verts_cap;\n    const u8 *mapped_vertices;")
band_engine_site("    dc.n_immediate = 0;" "    dc.n_immediate = 0;\n    dc.mapped_vertices = NULL;")
band_engine_site("    if (!dc_reserve_verts((u64)dc.n_refs * layout->stride)) {" [=[    dc.mapped_vertices = band_vk_fetch_mesh(&dc.fetch_plan, dc.refs, dc.n_refs);
    if (dc.mapped_vertices) {
        dc.n_verts = dc.n_refs;
        return;
    }
    if (!dc_reserve_verts((u64)dc.n_refs * layout->stride)) {]=])
band_engine_site("    g.be->draw(g.be->user, topology, dc.verts, uploaded, layout.stride,"
    "    g.be->draw(g.be->user, topology, dc.mapped_vertices ? dc.mapped_vertices : dc.verts, uploaded, layout.stride,")
band_engine_site("#include \"rsx_vertex_formats.h\"" [=[#include "rsx_vertex_formats.h"
#include "vertex_remap.h"
#include "interleaved_vertices.h"
extern const u8 *band_vk_fetch_mesh(const rsx_vertex_fetch_plan *, const rsx_vertex_ref *, u32);]=])
band_engine_site("rsx_vertex_remap_build(&dc.ref_remap, dc.refs, dc.n_refs, &unique)"
    "band_vertex_remap(&dc.ref_remap, dc.refs, dc.n_refs, &unique)")
band_engine_site("    if (!rsx_vertex_fetch_many(&dc.fetch_plan, dc.refs, dc.n_refs,"
    [=[    if (!band_fetch_interleaved(&dc.fetch_plan, dc.refs, dc.n_refs, dc.verts, NULL, NULL) &&
        !rsx_vertex_fetch_many(&dc.fetch_plan, dc.refs, dc.n_refs,]=])

include("${CMAKE_CURRENT_LIST_DIR}/vulkan_mesh_stream.cmake")
string(APPEND engine_code [=[

#include "transform_upload.h"
int band_engine_transform(u32 method, const u8 *source, u32 count) {
    return g.ready && band_dispatch_transform(&g.rsx, method, source, count);
}
]=])
include("${CMAKE_CURRENT_LIST_DIR}/vulkan_texture_source.cmake")
set(adapted_engine "${CMAKE_CURRENT_BINARY_DIR}/band_draw_engine.c")
file(GENERATE OUTPUT "${adapted_engine}" CONTENT "${engine_code}")
set_property(SOURCE "${engine_source}" TARGET_DIRECTORY ps3recomp_runtime PROPERTY HEADER_FILE_ONLY ON)
target_sources(ps3recomp_runtime PRIVATE "${adapted_engine}")
set_source_files_properties("${adapted_engine}" TARGET_DIRECTORY ps3recomp_runtime PROPERTIES
    INCLUDE_DIRECTORIES "${PS3RECOMP_DIR}/libs/video;${CMAKE_CURRENT_LIST_DIR}")
