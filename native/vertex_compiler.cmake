# Compile both stages with the same shader model. Include that choice in
# both bytecode hashes. A failed compile or PSO falls back to the SDK pair.
band_replace_live_site("stage compiler interface" "static ID3D12PipelineState* build_pso(" [=[
extern void *band_open_vertex_compiler(ID3D12Device *device);
extern void band_close_vertex_compiler(void *session);
extern ID3DBlob *band_compile_stage(void *session, const char *source, size_t length, int vertex);
extern _Bool band_indexed_vertex(const char *source, size_t length);

static ID3D12PipelineState* band_compile_pipeline(int dxil,]=])
foreach(stage IN ITEMS vs ps)
    band_replace_live_site("cache identity for ${stage}" "        ${stage}_hlsl, ${stage}_length, 1469598103934665603ull);"
        "        ${stage}_hlsl, ${stage}_length, dxil ? 0x4458494c534d3630ull : 1469598103934665603ull);")
endforeach()
band_replace_live_site("indexed vertex compiler" "            vs_hr = D3DCompile(" [=[
            if (dxil) {
                vs = band_compile_stage(g.vertex_compiler, vs_hlsl, vs_length, 1);
                if (!vs) return NULL;
            } else vs_hr = D3DCompile(]=])
band_replace_live_site("indexed pixel compiler" "            ps = band_compile_pixel_locals(ps_hlsl, ps_length, band_compile_pixel_source);" [=[
            if (dxil) {
                ps = band_compile_stage(g.vertex_compiler, ps_hlsl, ps_length, 0);
                if (!ps) {
                    vs->lpVtbl->Release(vs);
                    return NULL;
                }
            } else ps = band_compile_pixel_locals(ps_hlsl, ps_length, band_compile_pixel_source);]=])
band_replace_live_site("indexed pipeline selection" "static int ld_current_vertex_layout(" [=[
// Keep working DXBC entries across upgrades. The regular load still verifies
// the source and header before using any bytes from this file.
static int band_has_stage_file(u32 stage, const char *source, u32 length, int dxil) {
    char path[MAX_PATH];
    const u64 hash = fnv1a(source, length, dxil ? 0x4458494c534d3630ull : 1469598103934665603ull);
    return shader_disk_cache_path(path, stage, hash, length) &&
           GetFileAttributesA(path) != INVALID_FILE_ATTRIBUTES;
}

static int band_use_dxil(const char *vertex, u32 length) {
    return g.vertex_compiler && band_indexed_vertex(vertex, length) &&
           !band_has_stage_file('V', vertex, length, 0);
}

static ID3D12PipelineState* build_pso(
    const char* vertex, const char* pixel, const render_state_t* state,
    const rsx_vertex_layout_plan* layout, int packed)
{
    const u32 length = (u32)strlen(vertex);
    if (band_use_dxil(vertex, length)) {
        ID3D12PipelineState *pipeline = band_compile_pipeline(1, vertex, pixel, state, layout, packed);
        if (pipeline) return pipeline;
        fprintf(stderr, "[pipelines] DXC pipeline unavailable, retrying with FXC\n");
    }
    return band_compile_pipeline(0, vertex, pixel, state, layout, packed);
}
static int ld_current_vertex_layout(]=])
