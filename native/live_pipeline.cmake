# Reuse the exact SDK descriptor after motion and lighting have extended it.
foreach(slot IN ITEMS slot i)
    band_replace_live_site("interpreter hit ${slot}" "            return g.psos[${slot}].pso;"
        "            g.vertex_program_slot = ${slot};\n            return g.psos[${slot}].pso;")
endforeach()
band_replace_live_site("new interpreter slot" "    g.psos[g.n_psos].key = key;"
    "    g.vertex_program_slot = g.n_psos;\n    g.psos[g.n_psos].key = key;")
band_replace_live_site("interpreter constant storage"
    "    const u32 constant_bytes = g.draw_flags == BAND_GEOMETRY ? 2 * CB_BLOCK_ALIGNED : CB_BLOCK_ALIGNED;"
    [=[
    const u32 *instructions = g.vertex_programs[g.vertex_program_slot];
    _Static_assert(CB_BLOCK_BYTES + 512u * 16u <= 2 * CB_BLOCK_ALIGNED, "Review interpreter constants");
    const u32 constant_bytes = (instructions || g.draw_flags == BAND_GEOMETRY)
        ? 2 * CB_BLOCK_ALIGNED : CB_BLOCK_ALIGNED;]=])
# Both allocation attempts must reserve the complete extended constant block.
band_replace_live_site("extended constants after recycling" [=[
        vertex_cb_plan = rsx_vertex_constant_ring_plan(
            g.cb_used, CB_RING_BYTES, CB_BLOCK_ALIGNED,
            &vertex_cb_offset);]=] [=[
        vertex_cb_plan = rsx_vertex_constant_ring_plan(
            g.cb_used, CB_RING_BYTES, constant_bytes,
            &vertex_cb_offset);]=])
band_replace_live_site("upload interpreted operations"
    "        memcpy(cbdst + 512 * 16, xf, sizeof(xf));" [=[
        memcpy(cbdst + 512 * 16, xf, sizeof(xf));
        if (instructions)
            memcpy(cbdst + CB_BLOCK_BYTES, instructions, (1u + instructions[0]) * 16u);]=])

# Only device creation and the immutable layout are shared with the worker.
set(first_field "    D3D12_INPUT_ELEMENT_DESC il[16];")
set(last_field "    pd.SampleDesc.Count = 1;")
string(FIND "${live_code}" "static ID3D12PipelineState* band_compile_pipeline(" function_start)
string(SUBSTRING "${live_code}" ${function_start} -1 implementation)
string(FIND "${implementation}" "${first_field}" start)
string(FIND "${implementation}" "${last_field}" end)
if(start LESS 0 OR end LESS_EQUAL start)
    message(FATAL_ERROR "Review the graphics pipeline descriptor boundary")
endif()
string(LENGTH "${last_field}" suffix)
math(EXPR length "${end} - ${start} + ${suffix}")
string(SUBSTRING "${implementation}" ${start} ${length} descriptor)
band_replace_live_site("shared pipeline descriptor" "${descriptor}" [=[
    D3D12_INPUT_ELEMENT_DESC il[16];
    D3D12_GRAPHICS_PIPELINE_STATE_DESC pd =
        band_pipeline_descriptor(vs, ps, rs, masked_layout, packed_offsets, il);]=])
string(REPLACE "${first_field}" "" descriptor "${descriptor}")
band_replace_live_site("isolated device descriptor" "static ID3D12PipelineState* band_compile_pipeline("
    "static D3D12_GRAPHICS_PIPELINE_STATE_DESC band_pipeline_descriptor(
    ID3DBlob *vs, ID3DBlob *ps, const render_state_t *rs,
    const rsx_vertex_layout_plan *masked_layout, int packed_offsets, D3D12_INPUT_ELEMENT_DESC *il) {
${descriptor}
    return pd;
}
static ID3D12PipelineState* band_compile_pipeline(")

# The SDK updates shared statistics and uses one temporary file per key.
# Serialize only cache I/O. Shader compilation and driver calls stay outside.
band_replace_live_site("private cache read" "static ID3DBlob* shader_disk_cache_load("
    "static ID3DBlob* band_read_stage_file(")
band_replace_live_site("private cache write" "static void shader_disk_cache_store("
    "static void band_write_stage_file(")
band_replace_live_site("stage file synchronization" "static ID3DBlob* shader_blob_cache_find("
    "#include \"${CMAKE_CURRENT_LIST_DIR}/stage_files.h\"\nstatic ID3DBlob* shader_blob_cache_find(")
