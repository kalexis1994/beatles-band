# Leave the guest's 1080p render targets and movie uploads intact. Only the
# final presentation target may have a different extent or color space.
band_replace_live_site("output resources" "    IDXGISwapChain3*           swap;" [=[
    IDXGISwapChain3*           swap;
    HWND output_window;
    IDXGIAdapter3 *performance_adapter;
    LARGE_INTEGER performance_frequency;
    LONGLONG performance_wait;
    u64 performance_last_draws, performance_video_bytes;
    _Bool performance_enabled;
    u32 output_width, output_height, output_hdr, output_sync, output_fullscreen;
    ID3D12Resource *output_source;
    ID3D12DescriptorHeap *output_heap;
    ID3D12PipelineState *output_hdr_pipeline;
    float output_headroom;
    u32 material_anisotropy;
    float scene_filters[3];
    _Bool stage_lighting, lighting_failed, light_valid[MAX_SURFACES];
    ID3D12Resource *light[MAX_SURFACES];
]=])
band_replace_live_site("HDR pipeline identity" "static ID3D12PipelineState* ld_scaled_blit_pso(DXGI_FORMAT fmt)" [=[
static ID3D12PipelineState* band_scaled_pipeline(DXGI_FORMAT fmt, int hdr)]=])
band_replace_live_site("HDR lookup" "        if (g_sblit_pso[i].pso && g_sblit_pso[i].fmt == fmt) return g_sblit_pso[i].pso;" [=[
        if (!hdr && g_sblit_pso[i].pso && g_sblit_pso[i].fmt == fmt) return g_sblit_pso[i].pso;
    if (hdr && g.output_hdr_pipeline) return g.output_hdr_pipeline;]=])
# The SDK reserves a float4 after the guest constants and uses only X
# for the alpha reference. YZW select AA, focus and gradients without new PSOs.
band_replace_live_site("scene quality constant" "        &g.fp_alpha_ref, sizeof(g.fp_alpha_ref));" [=[
        &g.fp_alpha_ref, sizeof(g.fp_alpha_ref));
    memcpy(destination + value_slots * 16u + sizeof(float), g.scene_filters, sizeof(g.scene_filters));]=])
include("${CMAKE_CURRENT_LIST_DIR}/stage_light.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/motion.cmake")
set(hdr_shader "${CMAKE_CURRENT_LIST_DIR}/display_hdr.hlsl")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${hdr_shader}")
file(READ "${hdr_shader}" hdr_source)
string(REPLACE "\n" "\\n\"\n        \"" hdr_source "${hdr_source}")
band_replace_live_site("HDR transform" [=[        "float4 ps(V i) : SV_Target { return t0.SampleLevel(s0, i.uv, 0); }\n";]=]
    "        \"float4 ps(V i) : SV_Target { return t0.SampleLevel(s0, i.uv, 0); }\\n\"\n        \"${hdr_source}\";")
band_replace_live_site("display constants" "cbuffer C : register(b0) { float4 r; };"
    "cbuffer C : register(b0) { float4 r; float headroom; };")
band_replace_live_site("display root layout" [=[
        range.NumDescriptors = 1;
        D3D12_ROOT_PARAMETER p[2] = {0};
        p[0].ParameterType = D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        p[0].Constants.Num32BitValues = 4;
        p[0].ShaderVisibility = D3D12_SHADER_VISIBILITY_VERTEX;]=] [=[
        range.NumDescriptors = 2;
        D3D12_ROOT_PARAMETER p[2] = {0};
        p[0].ParameterType = D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        p[0].Constants.Num32BitValues = 5;
        p[0].ShaderVisibility = D3D12_SHADER_VISIBILITY_ALL;]=])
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
    "    if (g.ready) band_prepare_song_frame(g.pipeline_cache, g.texture_cache);\n    if (g.ready) band_update_output(0);\n    band_update_lighting();")
foreach(reason IN ITEMS MOVIE_PRESENT PRESENT)
    set(light_slot "LD_INVALID_SURFACE")
    if(reason STREQUAL "PRESENT")
        set(light_slot "target")
    endif()
    band_replace_live_site("output pass ${reason}" "    ld_flush(LD_FLUSH_${reason});"
        "    if (bb != g.backbuf[bbi]) band_draw_output(bbi, ${light_slot});\n    ld_flush(LD_FLUSH_${reason});")
endforeach()
string(REPLACE "ID3D12Resource* bb = g.backbuf[bbi];"
    "ID3D12Resource* bb = band_output_target(bbi);" live_code "${live_code}")
string(REPLACE "Present(g.swap, 1, 0)" "Present(g.swap, g.output_sync, 0)" live_code "${live_code}")
band_replace_live_site("display cleanup" "    ld_flush(LD_FLUSH_SHUTDOWN);"
    "    ld_flush(LD_FLUSH_SHUTDOWN);\n    band_close_output();")
