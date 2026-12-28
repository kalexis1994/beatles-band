band_replace_live_site("device pipeline library" "static ID3D12PipelineState* band_compile_pipeline("
    "#include \"${CMAKE_CURRENT_LIST_DIR}/driver_library.h\"\nstatic ID3D12PipelineState* band_compile_pipeline(")
band_replace_live_site("restore graphics pipeline" [=[
    HRESULT hr = g.dev->lpVtbl->CreateGraphicsPipelineState(
        g.dev, &pd, &IID_ID3D12PipelineState, (void**)&pso);]=] [=[
    HRESULT hr = band_graphics_pipeline(&pd, rs, masked_layout, packed_offsets, &pso);]=])
foreach(stage IN ITEMS vs ps)
    set(counter "g_ld_profile.total.${stage}_compile_calls++;")
    band_replace_live_site("count ${stage} compiler calls" "#if defined(YZ_PERF_PROFILE)\n            ${counter}"
        "            ++g.stage_compiles;\n#if defined(YZ_PERF_PROFILE)\n            ${counter}")
endforeach()
