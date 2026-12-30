#pragma once

// Only the render thread may touch the SDK translators. Feed them the
// program length used by live draws, excluding any CGB alignment padding.
static int band_decompile_material(_Bool vertex, u32 control, u32 cube_mask, u32 alpha_func, const u8 *code,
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
        return 1;
    }
    const u32 length = rsx_fp_program_size(code, size);
    u32 constants = 0;
    if (!length || length > size || rsx_fp_decompile_buffered_ex(
        code, length, control, cube_mask, source, capacity, &constants) <= 0) return 0;
    return !alpha_func || rsx_fp_apply_alpha_test_buffered(source, capacity, alpha_func) >= 0;
}
