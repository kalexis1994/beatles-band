#pragma once

// Only the render thread may touch the SDK translators. Feed them the
// program length used by live draws, excluding any CGB alignment padding.
static int band_translate_material(_Bool vertex, u32 control, u32 cube_mask, u32 alpha_func, const u8 *code,
                                   u32 size, u8 *output, u32 capacity) {
    char *source = (char *)output;
    if (vertex) {
        const u32 length = rsx_vp_program_size_instrs(code, size) * 16;
        if (!length || length > size) return 0;
        rsx_vp_set_branch_base(0);
        rsx_vp_set_branch_bits(0);
        if (rsx_vp_decompile_compact_ex(code, length, 0, 0xffff, source, capacity) <= 0)
            return 0;
        const u32 bytes = (u32)strnlen(source, capacity);
        if (bytes >= capacity) return 0;
        return band_use_dxil(source, bytes) ? 2 : 1;
    }
    const u32 length = rsx_fp_program_size(code, size);
    u32 constants = 0;
    if (!length || length > size || rsx_fp_decompile_buffered_ex(
        code, length, control, cube_mask, source, capacity, &constants) <= 0) return 0;
    return !alpha_func || rsx_fp_apply_alpha_test_buffered(source, capacity, alpha_func) >= 0;
}

// Only the startup thread probes the driver's selected model. A file is a
// scheduling hint. The live cache loader still verifies the full source.
static u32 band_probe_stage(_Bool vertex, _Bool dxil, const u8 *bytes, u32 length) {
    const char *source = (const char *)bytes;
    if (vertex) dxil = band_use_dxil(source, length);
    const int present = band_has_stage_file(vertex ? 'V' : 'P', source, length, dxil);
    return (present ? 1u : 0u) | (dxil ? 2u : 0u);
}

// Disk cache counters and the DXC instance belong to the renderer. Serialize
// their use while independent D3DCompile calls run on the startup workers.
static int band_compile_material(_Bool vertex, _Bool dxil, const u8 *bytes,
                                 u32 length, u64 *hash) {
    static SRWLOCK disk = SRWLOCK_INIT;
    static SRWLOCK compiler = SRWLOCK_INIT;
    const char *source = (const char *)bytes;
    const u32 stage = vertex ? 'V' : 'P';
    *hash = fnv1a(source, length, dxil ? 0x4458494c534d3630ull : 1469598103934665603ull);
    AcquireSRWLockExclusive(&disk);
    ID3DBlob *blob = shader_disk_cache_load(stage, source, length, *hash);
    ReleaseSRWLockExclusive(&disk);
    if (blob) {
        blob->lpVtbl->Release(blob);
        return 1;
    }
    if (dxil) {
        AcquireSRWLockExclusive(&compiler);
        blob = band_compile_stage(g.vertex_compiler, source, length, vertex);
        ReleaseSRWLockExclusive(&compiler);
    } else if (vertex) {
        if (FAILED(D3DCompile(source, length, "xvs", NULL, NULL, "main",
                              "vs_5_0", 0, 0, &blob, NULL))) {
            if (blob) blob->lpVtbl->Release(blob);
            return 0;
        }
    } else {
        blob = band_compile_pixel_locals(source, length, band_compile_pixel_source);
        if (!blob) blob = band_compile_pixel_source(source, length);
    }
    if (!blob) return 0;
    AcquireSRWLockExclusive(&disk);
    shader_disk_cache_store(stage, source, length, *hash, blob);
    ReleaseSRWLockExclusive(&disk);
    blob->lpVtbl->Release(blob);
    return 2;
}
