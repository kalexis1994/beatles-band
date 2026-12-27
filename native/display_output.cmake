# Leave the guest's 1080p render targets and movie uploads intact. Only the
# final presentation target may have a different extent or color space.
band_replace_live_site("output resources" "    IDXGISwapChain3*           swap;" [=[
    IDXGISwapChain3*           swap;
    HWND output_window;
    u32 output_width, output_height, output_hdr, output_sync, output_fullscreen;
    ID3D12Resource *output_source;
    ID3D12DescriptorHeap *output_heap;
    ID3D12PipelineState *output_hdr_pipeline;
]=])
band_replace_live_site("HDR pipeline identity" "static ID3D12PipelineState* ld_scaled_blit_pso(DXGI_FORMAT fmt)" [=[
static ID3D12PipelineState* band_scaled_pipeline(DXGI_FORMAT fmt, int hdr)]=])
band_replace_live_site("HDR lookup" "        if (g_sblit_pso[i].pso && g_sblit_pso[i].fmt == fmt) return g_sblit_pso[i].pso;" [=[
        if (!hdr && g_sblit_pso[i].pso && g_sblit_pso[i].fmt == fmt) return g_sblit_pso[i].pso;
    if (hdr && g.output_hdr_pipeline) return g.output_hdr_pipeline;]=])
band_replace_live_site("HDR transform" [=[        "float4 ps(V i) : SV_Target { return t0.SampleLevel(s0, i.uv, 0); }\n";]=] [=[
        "float4 ps(V i) : SV_Target { return t0.SampleLevel(s0, i.uv, 0); }\n"
        "float4 scrgb(V i) : SV_Target {\n"
        "    float3 c = saturate(ps(i).rgb);\n"
        "    float3 linear_rgb = lerp(c / 12.92, pow((c + 0.055) / 1.055, 2.4), step(0.04045, c));\n"
        "    return float4(linear_rgb * (203.0 / 80.0), 1.0); }\n";]=])
band_replace_live_site("HDR pixel entry" [=["scaled_blit", NULL, NULL, "ps", "ps_5_0"]=]
    [=["scaled_blit", NULL, NULL, hdr ? "scrgb" : "ps", "ps_5_0"]=])
band_replace_live_site("HDR cache" "    for (int i = 0; i < 4; i++)\n        if (!g_sblit_pso[i].pso)"
    "    if (hdr) return g.output_hdr_pipeline = pso;\n    for (int i = 0; i < 4; i++)\n        if (!g_sblit_pso[i].pso)")
band_replace_live_site("SDR surface blit" "ld_scaled_blit_pso(d->fmt)" "band_scaled_pipeline(d->fmt, 0)")
band_replace_live_site("display adapter" "int rsx_live_draw_init(void* hwnd, u32 width, u32 height,"
    "#include \"${CMAKE_CURRENT_LIST_DIR}/display_output.h\"\nint rsx_live_draw_init(void* hwnd, u32 width, u32 height,")
band_replace_live_site("startup mode" "    g.enabled = 1;" [=[
    g.output_window = (HWND)hwnd;
    g.output_width = width;
    g.output_height = height;
    g.output_sync = 1;
    band_update_output(1);
    if (!g.ready) return -1;
    g.enabled = 1;]=])
band_replace_live_site("output request" "    if (g.ready) band_prepare_song_frame(g.pipeline_cache, g.texture_cache);"
    "    if (g.ready) band_prepare_song_frame(g.pipeline_cache, g.texture_cache);\n    if (g.ready) band_update_output(0);")
foreach(reason IN ITEMS MOVIE_PRESENT PRESENT)
    band_replace_live_site("output pass ${reason}" "    ld_flush(LD_FLUSH_${reason});"
        "    if (bb != g.backbuf[bbi]) band_draw_output(bbi);\n    ld_flush(LD_FLUSH_${reason});")
endforeach()
string(REPLACE "ID3D12Resource* bb = g.backbuf[bbi];"
    "ID3D12Resource* bb = band_output_target(bbi);" live_code "${live_code}")
string(REPLACE "Present(g.swap, 1, 0)" "Present(g.swap, g.output_sync, 0)" live_code "${live_code}")
band_replace_live_site("display cleanup" "    ld_flush(LD_FLUSH_SHUTDOWN);"
    "    ld_flush(LD_FLUSH_SHUTDOWN);\n    band_close_output();")
