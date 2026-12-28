# Analyze the exact input stream once. The layout and pipeline for the same
# draw consume the same result. Dynamic branch registers are still read live.
band_replace_live_site("vertex analysis adapter"
    "static int ld_current_vertex_layout(rsx_vertex_layout_plan* layout)" [=[
typedef struct BandVertexProgram {
    u64 key;
    u32 inputs, texture_units, uses_branch_bits, instructions;
} BandVertexProgram;
_Static_assert(RSX_DSP_VP_INSTR == 544 && sizeof(BandVertexProgram) == 24, "Review vertex analysis ABI");
extern BandVertexProgram band_vertex_program(void *, const u8 *, u32,
                                              BandVertexProgram (*)(const u8 *, u32));
static BandVertexProgram band_analyze_program(const u8 *code, u32 instructions)
{
    rsx_vp_input_analysis analysis = {0xFFFFu, 0};
    const u32 bytes = instructions * 16u;
    if (rsx_vp_analyze_inputs(code, bytes, &analysis) != (int)instructions || !analysis.exact)
        analysis.input_mask = 0xFFFFu;
    return (BandVertexProgram){fnv1a(code, bytes, 1469598103934665603ull), analysis.input_mask,
        vp_txl_unit_mask(code, instructions), (u32)rsx_vp_uses_branch_bits(code, bytes), instructions};
}

static int ld_current_vertex_layout(rsx_vertex_layout_plan* layout, BandVertexProgram *program)]=])
band_replace_live_site("layout program query" [=[
    rsx_vp_input_analysis analysis = {0xFFFFu, 0};
    if (!vp_instrs ||
        rsx_vp_analyze_inputs(
            vp_uc, vp_instrs * 16, &analysis) != (int)vp_instrs ||
        !analysis.exact)
        analysis.input_mask = 0xFFFFu;
    ld_layout_plan_get(analysis.input_mask, layout);]=] [=[
    *program = band_vertex_program(g.translations, vp_uc, vp_instrs, band_analyze_program);
    ld_layout_plan_get(program->inputs, layout);]=])
band_replace_live_site("draw program" "    ld_current_vertex_layout(&used_layout);" [=[
    BandVertexProgram program = {0};
    ld_current_vertex_layout(&used_layout, &program);]=])
band_replace_live_site("pipeline program argument" "    ID3D12PipelineState* pso = get_pso("
    "    ID3D12PipelineState* pso = get_pso(program,")
band_replace_live_site("pipeline program parameter" "static ID3D12PipelineState* get_pso("
    "static ID3D12PipelineState* get_pso(BandVertexProgram program,")
band_replace_live_site("pipeline program length"
    "    const u32 vp_instrs = rsx_vp_program_size_instrs(vp_uc, (RSX_DSP_VP_INSTR - start) * 16);"
    "    const u32 vp_instrs = program.instructions;")
band_replace_live_site("vertex texture usage" "const u32 txl_mask = vp_txl_unit_mask(vp_uc, vp_instrs);"
    "const u32 txl_mask = program.texture_units;")
band_replace_live_site("vertex branch usage"
    "const int vp_branch_bits_used = rsx_vp_uses_branch_bits(vp_uc, vp_instrs * 16);"
    "const int vp_branch_bits_used = program.uses_branch_bits;")
