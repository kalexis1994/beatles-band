# Preserve tiled footprint validation, sparse checks and the full rehash
# cadence. The shared Rust fingerprint covers the complete mapped span.
band_engine_site([=[    u64 hash = 1469598103934665603ull;
    u32 i = 0;
    for (; i + 8 <= span; i += 8) {
        u64 word;
        memcpy(&word, src + i, sizeof(word));
        hash ^= word;
        hash *= 1099511628211ull;
    }
    for (; i < span; i++) { hash ^= src[i]; hash *= 1099511628211ull; }
    *readable = 1;
    return hash;]=] [=[    extern u64 band_texture_fingerprint(const u8 *, u32);
    *readable = 1;
    return band_texture_fingerprint(src, span);]=])

# RSX DXT levels are already packed BC blocks. Let Vulkan borrow the mapped
# face synchronously. Volumes, cubes and unsupported layouts retain SDK decoding.
band_engine_site([=[    for (u32 f = 0; f < faces; f++) {
        const u8* face = src + (size_t)f * face_stride;]=] [=[    extern int band_vk_upload_blocks(u32, const u8 *, u32, u32);
    if (!cube && depth <= 1 && lv[0].tl.compressed &&
        band_vk_upload_blocks(handle, src, span, nlv)) return handle;
    for (u32 f = 0; f < faces; f++) {
        const u8* face = src + (size_t)f * face_stride;]=])
