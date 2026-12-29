#pragma once

// The heap lives through the last release of every placed texture. It is
// only used for BC textures. Render targets and depth stay independent.
#define BAND_TEXTURE_HEAP_BYTES (64ull * 1024 * 1024)
extern u64 band_texture_heap_offset(u64 used, u64 capacity, u64 size, u64 alignment);

enum { BAND_MAX_MIPS = 14, BAND_MAX_LEVELS = 6 * BAND_MAX_MIPS };
enum { BAND_UPLOAD_REJECT, BAND_UPLOAD_APPEND, BAND_UPLOAD_REWIND };
extern u32 band_texture_upload_plan(const u32 (*extents)[BAND_MAX_LEVELS][2],
                                    u32 count, u32 used, u32 capacity);

static int band_reserve_texture_upload(const tex_level_t *levels, u32 mips, u32 faces) {
    if (!levels || !mips || mips > BAND_MAX_MIPS || (faces != 1 && faces != 6)) return 0;
    u32 extents[BAND_MAX_LEVELS][2] = {0};
    for (u32 i = 0; i < mips * faces; ++i) {
        if (!levels[i].data) return 0;
        extents[i][0] = levels[i].row_bytes;
        extents[i][1] = levels[i].rows;
    }
    const u32 plan = band_texture_upload_plan(&extents, mips * faces, g.upload_used, UPLOAD_SIZE);
    if (plan == BAND_UPLOAD_REWIND) {
        ld_flush(LD_FLUSH_PRELOAD);
        return g.ready && !g.upload_used;
    }
    return plan == BAND_UPLOAD_APPEND;
}

static void band_open_texture_heap(void) {
    if (getenv("BAND_NO_TEXTURE_HEAP")) return;
    D3D12_HEAP_DESC heap = {0};
    heap.SizeInBytes = BAND_TEXTURE_HEAP_BYTES;
    heap.Properties.Type = D3D12_HEAP_TYPE_DEFAULT;
    heap.Flags = D3D12_HEAP_FLAG_ALLOW_ONLY_NON_RT_DS_TEXTURES;
    if (FAILED(g.dev->lpVtbl->CreateHeap(g.dev, &heap, &IID_ID3D12Heap, (void **)&g.texture_heap)))
        fprintf(stderr, "[textures] Shared heap unavailable, using committed resources\n");
}

static ID3D12Resource *band_place_texture(const D3D12_RESOURCE_DESC *desc) {
    if (!g.texture_heap || (desc->Format != DXGI_FORMAT_BC1_UNORM &&
        desc->Format != DXGI_FORMAT_BC2_UNORM && desc->Format != DXGI_FORMAT_BC3_UNORM))
        return NULL;

    D3D12_RESOURCE_ALLOCATION_INFO allocation;
    g.dev->lpVtbl->GetResourceAllocationInfo(g.dev, &allocation, 0, 1, desc);
    const u64 offset = band_texture_heap_offset(g.texture_heap_used, BAND_TEXTURE_HEAP_BYTES,
                                               allocation.SizeInBytes, allocation.Alignment);
    if (offset == UINT64_MAX) return NULL;
    ID3D12Resource *texture = NULL;
    if (FAILED(g.dev->lpVtbl->CreatePlacedResource(g.dev, g.texture_heap, offset, desc,
            D3D12_RESOURCE_STATE_COPY_DEST, NULL, &IID_ID3D12Resource, (void **)&texture)))
        return NULL;
    g.texture_heap_used = offset + allocation.SizeInBytes;
    D3D12_RESOURCE_BARRIER activation = {0};
    activation.Type = D3D12_RESOURCE_BARRIER_TYPE_ALIASING;
    activation.Aliasing.pResourceAfter = texture;
    g.list->lpVtbl->ResourceBarrier(g.list, 1, &activation);
    return texture;
}
