# Use a distinct cached pipeline for a guest RGBA8 target with an FP16
# companion. Native float targets and multiple guest outputs keep their ABI.
band_replace_live_site("light descriptors" "hd.NumDescriptors = LD_SWAP_BUFFERS + MAX_SURFACES;"
    "hd.NumDescriptors = LD_SWAP_BUFFERS + 2 * MAX_SURFACES;")
band_replace_live_site("stage lighting adapter" "void rsx_live_draw_note_resolve(u32 src_loc, u32 src_abs, u32 dst_loc, u32 dst_abs)"
    "#include \"${CMAKE_CURRENT_LIST_DIR}/stage_light.h\"\nvoid rsx_live_draw_note_resolve(u32 src_loc, u32 src_abs, u32 dst_loc, u32 dst_abs)")
band_replace_live_site("save or restore stage light" "    ld_surface_note_write((u32)di, LD_SURFACE_WRITE_COPY);"
    "    band_copy_light((u32)si, (u32)di, dx, dy, &box, b);\n    ld_surface_note_write((u32)di, LD_SURFACE_WRITE_COPY);")
band_replace_live_site("light pipeline key" "    g.fp_alpha_ref = rsx_fp_alpha_ref(" [=[
    if (g.stage_lighting) {
        rsx_dsp_surface pass;
        rsx_dsp_get_surface(&g.rsx, &pass);
        if (band_stage_target(&pass)) rs.rt_fp16 = BAND_COLOR_AND_LIGHT;
    }
    g.fp_alpha_ref = rsx_fp_alpha_ref(]=])
band_replace_live_site("light plane layout" [=[
        pd.RTVFormats[r] = rs->rt_fp16 ? DXGI_FORMAT_R16G16B16A16_FLOAT
                                       : DXGI_FORMAT_R8G8B8A8_UNORM;]=] [=[
        pd.RTVFormats[r] = rs->rt_fp16 == 1 ? DXGI_FORMAT_R16G16B16A16_FLOAT
                                            : DXGI_FORMAT_R8G8B8A8_UNORM;
    if (rs->rt_fp16 == BAND_COLOR_AND_LIGHT) {
        pd.NumRenderTargets = 2;
        pd.RTVFormats[1] = BAND_LIGHT_FORMAT;
    }]=])
band_replace_live_site("light shader exports" "    /* LD_HLSL_DUMP=<dir>: files named by the PSO key the draw CSV prints. */" [=[
    if (fi > 0 && rs.rt_fp16 == BAND_COLOR_AND_LIGHT &&
        !band_lighting_outputs(ps_hlsl, sizeof ps_hlsl)) {
        band_disable_stage_light("Unsupported shader output");
        rs.rt_fp16 = 0;
    }
    /* LD_HLSL_DUMP=<dir>: files named by the PSO key the draw CSV prints. */]=])
band_replace_live_site("light render binding" "        g.list->lpVtbl->OMSetRenderTargets(g.list, n_mrt, rtvs, FALSE," [=[
        if (n_mrt == 1 && band_stage_target(&sf)) {
            if (!band_begin_light(target)) {
                // This draw's PSO already expects two targets. Discard its second export.
                D3D12_RENDER_TARGET_VIEW_DESC discard = {0};
                discard.Format = BAND_LIGHT_FORMAT;
                discard.ViewDimension = D3D12_RTV_DIMENSION_TEXTURE2D;
                g.dev->lpVtbl->CreateRenderTargetView(g.dev, NULL, &discard, band_light_rtv(target));
            }
            rtvs[n_mrt++] = band_light_rtv(target);
        }
        g.list->lpVtbl->OMSetRenderTargets(g.list, n_mrt, rtvs, FALSE,]=])
band_replace_live_site("light clear" "        ld_surface_note_write(target, LD_SURFACE_WRITE_CLEAR);"
    "        band_clear_light(target);\n        ld_surface_note_write(target, LD_SURFACE_WRITE_CLEAR);")
