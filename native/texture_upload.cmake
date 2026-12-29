# Keep the same D3D12 resource, copy commands and retirement rules for
# direct uploads. Rust has already validated the complete append range.
band_replace_live_site("staged texture resource" [=[
static ID3D12Resource* create_texture_mipped(DXGI_FORMAT fmt, const tex_level_t* lv, u32 n)
{
    if (!band_reserve_texture_upload(lv, n, 1)) return NULL;]=] [=[
static ID3D12Resource* band_create_mips(DXGI_FORMAT fmt, const tex_level_t* lv, u32 n, int staged)
{
    if (!staged && !band_reserve_texture_upload(lv, n, 1)) return NULL;]=])
band_replace_live_site("staged texture footprint" [=[
        for (u32 y = 0; y < lv[m].rows; y++)
            memcpy(g.upload_mapped + start + (size_t)y * pitch,
                   lv[m].data + (size_t)y * lv[m].row_bytes, lv[m].row_bytes);]=] [=[
        if (!staged) {
#if defined(BAND_PROFILE_TEXTURE_UPLOAD)
            const LONGLONG copy_begin = ld_profile_qpc();
#endif
            if (pitch == lv[m].row_bytes) {
                memcpy(g.upload_mapped + start, lv[m].data, (size_t)pitch * lv[m].rows);
#if defined(BAND_PROFILE_TEXTURE_UPLOAD)
                band_scene_cost.bulk_bytes += (u64)pitch * lv[m].rows;
#endif
            } else {
                for (u32 y = 0; y < lv[m].rows; y++)
                    memcpy(g.upload_mapped + start + (size_t)y * pitch,
                           lv[m].data + (size_t)y * lv[m].row_bytes, lv[m].row_bytes);
            }
#if defined(BAND_PROFILE_TEXTURE_UPLOAD)
            band_scene_cost.copy_ticks += (u64)(ld_profile_qpc() - copy_begin);
#endif
        }]=])
band_replace_live_site("texture upload adapter" "static ID3D12Resource* create_texture_rgba("
    "#include \"${CMAKE_CURRENT_LIST_DIR}/texture_upload.h\"\nstatic ID3D12Resource* create_texture_rgba(")
band_replace_live_site("direct texture decode" "    u8* rgba[14] = {0};" [=[
    if (linear && t->pitch && ((u64)t->pitch * h > span || t->pitch < w * texel_size))
        return NULL;
    if (band_direct_upload_enabled() && g.upload_mapped && g.upload_used < UPLOAD_SIZE) {
        const BandTextureSource image = {base_fmt, w, h, n_mips,
            linear ? (t->pitch ? t->pitch : w * texel_size) : 0, remap};
        tex_level_t staged[BAND_MAX_MIPS];
        const u32 count = band_stage_mips(&image, src, span, staged);
        if (count) return band_create_mips(DXGI_FORMAT_R8G8B8A8_UNORM, staged, count, 1);
    }
    u8* rgba[14] = {0};]=])
