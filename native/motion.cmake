# Geometry motion uses a second FP16 attachment only on the color/depth
# pairs learned from validated focus composites in this gameplay session.
option(BAND_ENABLE_UPSCALERS "Include experimental local DLSS and FSR providers" OFF)
set(reconstruction_sdk "${CMAKE_CURRENT_LIST_DIR}/../local/reconstruction")
set(provider "${CMAKE_CURRENT_LIST_DIR}/reconstruction.cpp")
target_sources(${PORT_TARGET} PRIVATE "${provider}")
get_filename_component(reconstruction_sdk "${reconstruction_sdk}" ABSOLUTE)
set(dlss "${reconstruction_sdk}/dlss/lib/Windows_x86_64")
if(BAND_ENABLE_UPSCALERS AND EXISTS "${dlss}/x64/nvsdk_ngx_d.lib" AND EXISTS "${reconstruction_sdk}/dlss/include/nvsdk_ngx_helpers.h")
    set_property(SOURCE "${provider}" APPEND PROPERTY INCLUDE_DIRECTORIES "${reconstruction_sdk}/dlss/include")
    set_property(SOURCE "${provider}" APPEND PROPERTY COMPILE_DEFINITIONS BAND_DLSS_ROOT=L"${dlss}/rel")
    target_link_libraries(${PORT_TARGET} PRIVATE "${dlss}/x64/nvsdk_ngx_d.lib")
endif()
if(BAND_ENABLE_UPSCALERS AND EXISTS "${reconstruction_sdk}/fsr/upscalers/include/ffx_upscale.h")
    set_property(SOURCE "${provider}" APPEND PROPERTY INCLUDE_DIRECTORIES "${reconstruction_sdk}/fsr" "${reconstruction_sdk}/fsr/api/include")
    set_property(SOURCE "${provider}" APPEND PROPERTY COMPILE_DEFINITIONS
        BAND_FSR_DLL=L"${reconstruction_sdk}/fsr/signedbin/amd_fidelityfx_upscaler_dx12.dll")
endif()

band_replace_live_site("motion attachments" "    u32 material_anisotropy;" [=[
    u32 material_anisotropy;
    struct BandReconstruction *reconstruction;
    void *motion_history;
    u32 provider, motion_support, motion_draws, motion_frames;
    u32 active_profile, scene_width, scene_height, scaled_draws, scene_slots[2];
    _Bool scaled_draw, input_dirty[2];
    ID3D12Resource *scene_inputs[3];
    float motion_jitter[2];
    LARGE_INTEGER motion_time;
    _Bool motion_playing, motion_written, motion_observed;
    u8 motion_flags[MAX_PSOS], draw_flags;
    _Bool motion_trace, sample_pending;
    ID3D12Resource *velocity_sample;
    ID3D12Resource *velocity, *reconstructed;]=])
band_replace_live_site("velocity descriptor" "hd.NumDescriptors = LD_SWAP_BUFFERS + 2 * MAX_SURFACES;"
    "hd.NumDescriptors = LD_SWAP_BUFFERS + 2 * MAX_SURFACES + 1;")
band_replace_live_site("scene SRV" "hd.NumDescriptors = SRV_CPU_HEAP_SLOTS;"
    "hd.NumDescriptors = SRV_CPU_HEAP_SLOTS + 3;")
band_replace_live_site("motion adapter" "#include \"${CMAKE_CURRENT_LIST_DIR}/stage_light.h\""
    "#include \"${CMAKE_CURRENT_LIST_DIR}/stage_light.h\"\n#include \"${CMAKE_CURRENT_LIST_DIR}/motion.h\"")
band_replace_live_site("motion pipeline layout" "    if (rs->rt_fp16 == BAND_COLOR_AND_LIGHT) {" [=[
    if (rs->rt_fp16 == BAND_COLOR_AND_MOTION) {
        pd.NumRenderTargets = 2;
        pd.RTVFormats[1] = DXGI_FORMAT_R16G16_FLOAT;
        pd.BlendState.IndependentBlendEnable = TRUE;
        pd.BlendState.RenderTarget[1] = pd.BlendState.RenderTarget[0];
        pd.BlendState.RenderTarget[1].RenderTargetWriteMask = D3D12_COLOR_WRITE_ENABLE_ALL;
    }
    if (rs->rt_fp16 == BAND_COLOR_AND_LIGHT) {]=])
band_replace_live_site("motion variant" "    g.fp_alpha_ref = rsx_fp_alpha_ref(" [=[
    g.scaled_draw = 0;
    const int record_motion = rs.depth_test && rs.depth_write && !rs.blend_enable && !vtex_mask && packed_payload;
    if (g.motion_playing && !rs.rt_fp16 && rs.rt_count == 1 && (record_motion || g.active_profile)) {
        rsx_dsp_surface pass;
        rsx_dsp_get_surface(&g.rsx, &pass);
        if (band_geometry_pass(&pass)) {
            g.scaled_draw = g.active_profile != 0;
            if (record_motion) rs.rt_fp16 = BAND_COLOR_AND_MOTION;
        }
    }
    g.fp_alpha_ref = rsx_fp_alpha_ref(]=])
band_replace_live_site("motion cache fallback" "            return g.psos[i].pso;"
    "            g.draw_flags = g.motion_flags[i];\n            return g.psos[i].pso;")
band_replace_live_site("motion shader pair" [=[
    if (vi > 0 && fi > 0)
        pso = band_build_pipeline(]=] [=[
    g.draw_flags = 0;
    if (vi > 0 && fi > 0 && rs.rt_fp16 == BAND_COLOR_AND_MOTION) {
        // Keep the original program available if a driver rejects a variant.
        char *pair = calloc(2, sizeof vs_hlsl);
        if (pair) {
            char *pixel = pair + sizeof vs_hlsl;
            memcpy(pair, vs_hlsl, strlen(vs_hlsl) + 1);
            memcpy(pixel, ps_hlsl, strlen(ps_hlsl) + 1);
            if (band_motion_shaders(pair, pixel, sizeof vs_hlsl))
                pso = band_build_pipeline(pair, pixel, &rs, masked_layout, packed_payload);
            free(pair);
        }
        if (pso) g.draw_flags = BAND_GEOMETRY;
        else {
            fprintf(stderr, "[motion] Unsupported geometry variant, using original pipeline\n");
            rs.rt_fp16 = 0;
        }
    } else if (fi > 0 && strstr(ps_hlsl, "band_sample_depth(") &&
               band_focus_composite(ps_hlsl, strlen(ps_hlsl))) g.draw_flags = BAND_FOCUS;
    if (vi > 0 && fi > 0 && !pso)
        pso = band_build_pipeline(]=])
band_replace_live_site("motion cache store" "    g.psos[g.n_psos].key = key;"
    "    g.motion_flags[g.n_psos] = g.draw_flags;\n    g.psos[g.n_psos].key = key;")
band_replace_live_site("motion constants size" "    u32 vertex_cb_offset = 0;"
    "    const u32 constant_bytes = g.draw_flags == BAND_GEOMETRY ? 2 * CB_BLOCK_ALIGNED : CB_BLOCK_ALIGNED;\n    u32 vertex_cb_offset = 0;")
string(REPLACE "CB_RING_BYTES, CB_BLOCK_ALIGNED, &vertex_cb_offset" "CB_RING_BYTES, constant_bytes, &vertex_cb_offset" live_code "${live_code}")
band_replace_live_site("advance motion ring" "    g.cb_used += CB_BLOCK_ALIGNED;" "    g.cb_used += constant_bytes;")
band_replace_live_site("geometry history" [=[
    memcpy(cbdst, g.rsx.constants, RSX_DSP_NUM_CONSTANTS * 16);
    memcpy(cbdst + 512 * 16, xf, sizeof(xf));]=] [=[
    if (g.draw_flags == BAND_GEOMETRY) {
        // Upload memory may be write-combined. Never read it back on the CPU.
        u32 transforms[1029][4];
        memcpy(transforms, g.rsx.constants, 512 * 16);
        memcpy(transforms[512], xf, sizeof(xf));
        const void *topology = dc.refs_remapped
            ? (const void *)dc.ref_remap.occurrence_to_unique : (const void *)dc.refs;
        const u32 topology_bytes = dc.refs_remapped
            ? dc.n_source_refs * sizeof(u32) : dc.n_refs * sizeof(rsx_vertex_ref);
        rsx_dsp_vertex_attr position;
        rsx_dsp_get_vertex_attr(&g.rsx, 0, &position);
        band_record_geometry(g.motion_history, g_ld_current_pso.vp_hash,
            ((u64)position.location << 32) | position.offset, vertex_data, (u32)draw_vb_bytes,
            dc.resident.bytes ? &dc.resident.fingerprint : NULL,
            topology, topology_bytes, transforms, g.scene_width, g.scene_height);
        memcpy(cbdst, transforms, sizeof(transforms));
        ++g.motion_draws;
    } else {
        memcpy(cbdst, g.rsx.constants, RSX_DSP_NUM_CONSTANTS * 16);
        memcpy(cbdst + 512 * 16, xf, sizeof(xf));
    }]=])
band_replace_live_site("bind motion" "        if (n_mrt == 1 && band_stage_target(&sf)) {" [=[
        if (g.draw_flags == BAND_GEOMETRY) {
            if (!g.motion_written) {
                const float zero[4] = {0};
                g.list->lpVtbl->ClearRenderTargetView(g.list, band_velocity_rtv(), zero, 0, NULL);
                g.motion_written = 1;
            }
            rtvs[n_mrt++] = band_velocity_rtv();
        }
        if (n_mrt == 1 && band_stage_target(&sf)) {]=])
band_replace_live_site("reconstruct before focus" [=[
    D3D12_CPU_DESCRIPTOR_HANDLE rtv = rtv_handle(LD_SWAP_BUFFERS + target);
    D3D12_CPU_DESCRIPTOR_HANDLE dsv; int have_dsv = 0;]=] [=[
    if (g.scaled_draws) band_resolve_inputs(slots);
    if (g.draw_flags == BAND_FOCUS && g.motion_playing && !g.motion_observed)
        band_reconstruct_scene(slots, ps_cb_offset);
    if (g.scaled_draws) band_bind_inputs(slots);
    D3D12_CPU_DESCRIPTOR_HANDLE rtv = rtv_handle(LD_SWAP_BUFFERS + target);
    D3D12_CPU_DESCRIPTOR_HANDLE dsv; int have_dsv = 0;]=])
band_replace_live_site("scene raster resolution" "    band_bind_scene_raster(&dvp, &sc," [=[
    if (!g.scaled_draw && band_enlarged(&g.surfaces[target])) band_canvas_raster(&dvp, &sc);
    if (g.scaled_draw || g.scaled_draws) band_scene_raster(&dvp, &sc, target, current_zslot);
    band_bind_scene_raster(&dvp, &sc,]=])
