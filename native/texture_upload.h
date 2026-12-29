#pragma once

typedef struct BandTextureSource {
    u32 format, width, height, mip_count, pitch, remap;
} BandTextureSource;
typedef struct BandMipExtent {
    u32 width, height, offset_bytes;
} BandMipExtent;
_Static_assert(sizeof(BandTextureSource) == 24 && sizeof(BandMipExtent) == 12,
               "Texture upload ABI mismatch");

extern u32 band_stage_texture(const BandTextureSource *, const u8 *, size_t,
                              u8 *, size_t, BandMipExtent (*)[BAND_MAX_MIPS]);

static ID3D12Resource *create_texture_mipped(DXGI_FORMAT format,
                                             const tex_level_t *levels, u32 count) {
    return band_create_mips(format, levels, count, 0);
}

static int band_direct_upload_enabled(void) {
    // These SDK diagnostics inspect the intermediate CPU pixels.
    static int enabled = -1;
    if (enabled < 0)
        enabled = !getenv("BAND_NO_DIRECT_TEXTURE_UPLOAD") &&
                  !getenv("LD_PLANE_DUMP") && !getenv("LD_TEXRGBA_DUMP");
    return enabled;
}

static u32 band_stage_mips(const BandTextureSource *source, const u8 *bytes,
                           u32 length, tex_level_t *levels) {
    const u32 start = (g.upload_used + 511u) & ~511u;
    if (start >= UPLOAD_SIZE) return 0;
    u8 *upload = g.upload_mapped + start;
    BandMipExtent extents[BAND_MAX_MIPS] = {0};
#if defined(BAND_PROFILE_TEXTURE_UPLOAD)
    const LONGLONG begin = ld_profile_qpc();
#endif
    const u32 count = band_stage_texture(source, bytes, length, upload, UPLOAD_SIZE - start, &extents);
#if defined(BAND_PROFILE_TEXTURE_UPLOAD)
    if (count) {
        band_scene_cost.direct_ticks += (u64)(ld_profile_qpc() - begin);
        ++band_scene_cost.direct_images;
    }
#endif
    for (u32 i = 0; i < count; ++i) {
        const BandMipExtent mip = extents[i];
        levels[i] = (tex_level_t){mip.width, mip.height, upload + mip.offset_bytes,
                                  mip.width * 4, mip.height};
    }
    return count;
}
