# Specialize the private Live Draw translation unit without changing the SDK.
set(live_source "${PS3RECOMP_DIR}/libs/video/rsx_live_draw.c")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${live_source}")
file(READ "${live_source}" live_code)

function(band_replace_live_site description before after)
    string(FIND "${live_code}" "${before}" first)
    string(FIND "${live_code}" "${before}" last REVERSE)
    if(first EQUAL -1 OR NOT first EQUAL last)
        message(FATAL_ERROR "Review Live Draw's ${description} for this SDK")
    endif()
    string(REPLACE "${before}" "${after}" adapted_code "${live_code}")
    set(live_code "${adapted_code}" PARENT_SCOPE)
endfunction()

# Only NV3089 copies use ordered view selection.
foreach(side IN ITEMS src dst)
    set(lookup "surface_containing(${side}_loc, ${side}_abs, ${side}_pitch, w, h, &")
    set(view "band_blit_view(${side}_loc, ${side}_abs, ${side}_pitch, w, h, ${side}_view, &")
    if(side STREQUAL "dst")
        band_replace_live_site("destination diagnostics" "const int di = ${lookup}" "const int di = ${view}")
    endif()
    band_replace_live_site("${side} blit lookup" "${lookup}" "${view}")
endforeach()

# The SDK batch decoder reuses each attribute's prepared mapping. It retains
# the per-element resolver for noncontiguous and unsupported attributes.
band_replace_live_site("compact vertex fetch" [=[
        for (u32 i = 0; i < dc.n_refs; i++) {
            u8* destination = layout->stride
                ? dc.compact_verts + (u64)i * layout->stride : NULL;
            if (!rsx_vertex_fetch_one(
                    &dc.fetch_plan, &dc.refs[i], destination)) {
                dc.fetch_ok = 0;
                return;
            }
        }
]=] [=[
        if (!rsx_vertex_fetch_many(&dc.fetch_plan, dc.refs, dc.n_refs, dc.compact_verts)) {
            dc.fetch_ok = 0;
            return;
        }
]=])

# Reuse the program hash for diagnostics. The profiling pass must never
# select a shader variant or mutate the current draw's texture bindings.
band_replace_live_site("vertex program key" [=[
    u64 key = fnv1a(
        vp_uc, vp_instrs * 16, 1469598103934665603ull);
]=] [=[
    const u64 vertex_program_key = fnv1a(
        vp_uc, vp_instrs * 16, 1469598103934665603ull);
    u64 key = vertex_program_key;
]=])
band_replace_live_site("vertex program diagnostics" [=[
    g_ld_current_pso.vp_hash = fnv1a(
        vp_uc, vp_instrs * 16, 1469598103934665603ull);
]=] "    g_ld_current_pso.vp_hash = vertex_program_key;\n")
band_replace_live_site("fragment program key"
    "key = rsx_fp_structural_hash(fp_uc, fp_size, key);"
    "key = band_fragment_key(fp_uc, fp_size, key);")

# Extend the descriptor key and create the corresponding material sampler.
band_replace_live_site("material sampler helpers"
    "static u32 sampler_slot(const rsx_dsp_texture* t, u64 key)"
    "#include \"${CMAKE_CURRENT_LIST_DIR}/material_sampler.h\"\nstatic u32 sampler_slot(const rsx_dsp_texture* t, u64 key)")
band_replace_live_site("sampler cache lookup"
    "sampler_slot(&t, sampler_key(&t))" "sampler_slot(&t, band_sampler_key(&t))")
band_replace_live_site("material sampler descriptor"
    "D3D12_SAMPLER_DESC sd = decode_sampler(t);"
    "D3D12_SAMPLER_DESC sd = band_sampler_descriptor(t, key);")
file(GENERATE OUTPUT "${CMAKE_CURRENT_BINARY_DIR}/band_live_draw.inc" CONTENT "${live_code}")
