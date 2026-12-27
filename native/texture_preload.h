#pragma once

typedef struct BandTextureKey {
    u32 format, width, height, mip_count;
    u64 content_hash;
} BandTextureKey;
_Static_assert(sizeof(BandTextureKey) == 24, "Texture key ABI mismatch");

typedef void *(*BandUploadTexture)(const BandTextureKey *, const u8 *, size_t, size_t);
extern void *band_prepare_textures(BandUploadTexture upload, void (*release)(void *));
extern void *band_find_texture(void *session, const BandTextureKey *key,
                               const u8 *source, size_t bytes);
extern void band_record_texture(void *session, const BandTextureKey *key,
                                const u8 *source, size_t bytes);
extern void band_finish_texture_frame(void *session, u32 frame);
extern void band_close_textures(void *session);

static void *band_upload_texture(const BandTextureKey *key, const u8 *source,
                                 size_t bytes, size_t upload_bytes) {
    rsx_dsp_texture texture = {0};
    texture.dimension = 2;
    texture.format = key->format;
    texture.width = key->width;
    texture.height = key->height;
    texture.mipmaps = key->mip_count;
    if (texture_source_span(&texture) != bytes ||
        (u64)((g.upload_used + 511u) & ~511u) + upload_bytes > UPLOAD_SIZE)
        return NULL;
    return decode_guest_texture(&texture, 0, source);
}

static void band_release_texture(void *handle) {
    ID3D12Resource *texture = handle;
    texture->lpVtbl->Release(texture);
}

// BC payloads are independent of channel remapping. Live Draw still
// creates the view from the actual guest registers for every cache slot.
static ID3D12Resource *band_load_texture(const rsx_dsp_texture *t, u32 remap, u64 hash) {
    if (!g.texture_cache || t->location != 0 || t->dimension != 2 || t->cubemap ||
        (t->format != TEX_FMT_DXT1 && t->format != TEX_FMT_DXT23 && t->format != TEX_FMT_DXT45))
        return decode_guest_texture_profiled(t, remap);
    const BandTextureKey key = {t->format, t->width, t->height, t->mipmaps, hash};
    const u32 bytes = texture_source_span(t);
    const u8 *source = bytes ? guest_ptr(t->location, t->offset, bytes) : NULL;
    ID3D12Resource *texture = band_find_texture(g.texture_cache, &key, source, bytes);
    if (texture) {
        texture->lpVtbl->AddRef(texture);
        return texture;
    }
    texture = decode_guest_texture_profiled(t, remap);
    if (texture) band_record_texture(g.texture_cache, &key, source, bytes);
    return texture;
}
