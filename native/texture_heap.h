#pragma once

// The heap lives through the last release of every placed texture. It is
// only used for BC textures. Render targets and depth stay independent.
#define BAND_TEXTURE_HEAP_BYTES (64ull * 1024 * 1024)
extern u64 band_texture_heap_offset(u64 used, u64 capacity, u64 size, u64 alignment);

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
