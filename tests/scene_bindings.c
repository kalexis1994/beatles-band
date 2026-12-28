// Record Direct3D calls without a GPU. A list reset must force bindings
// even when the next draw has the same values and uses the same ring.
#include <assert.h>
#include <stdint.h>
#include <d3d12.h>
typedef uint32_t u32;
enum { INDEX_BUFFER_SIZE = 8192 };
static unsigned views, clips, stencils, samplers, bindings, draws;

static void STDMETHODCALLTYPE viewport(ID3D12GraphicsCommandList *list, UINT count,
                                       const D3D12_VIEWPORT *value) {
    assert(count == 1 && value->Width == 1920);
    ++views;
}
static void STDMETHODCALLTYPE scissor(ID3D12GraphicsCommandList *list, UINT count,
                                      const D3D12_RECT *value) {
    assert(count == 1 && value->right == 1920);
    ++clips;
}
static void STDMETHODCALLTYPE stencil(ID3D12GraphicsCommandList *list, UINT value) {
    ++stencils;
}
static void STDMETHODCALLTYPE sampler(ID3D12GraphicsCommandList *list, UINT slot,
                                       D3D12_GPU_DESCRIPTOR_HANDLE table) {
    assert(slot == 2);
    ++samplers;
}
static D3D12_GPU_VIRTUAL_ADDRESS STDMETHODCALLTYPE address(ID3D12Resource *resource) {
    return 4096;
}
static void STDMETHODCALLTYPE indices(ID3D12GraphicsCommandList *list,
                                      const D3D12_INDEX_BUFFER_VIEW *view) {
    assert(view->BufferLocation == 4096 && view->SizeInBytes == INDEX_BUFFER_SIZE);
    assert(view->Format == DXGI_FORMAT_R32_UINT);
    ++bindings;
}
static void STDMETHODCALLTYPE draw(ID3D12GraphicsCommandList *list, UINT count, UINT instances,
                                   UINT start, INT base, UINT first) {
    assert(count == 6 && instances == 1 && !base && !first);
    assert(start == draws * 6);
    ++draws;
}

static struct {
    ID3D12GraphicsCommandList *list;
    ID3D12Resource *ib;
    D3D12_VIEWPORT scene_viewport;
    D3D12_RECT scene_scissor;
    u32 ib_used, scene_stencil;
    uint64_t scene_sampler_table;
    int scene_raster_bound, scene_index_bound;
} g;
#include "scene_bindings.h"

int main(void) {
    ID3D12GraphicsCommandListVtbl methods = {
        .RSSetViewports = viewport, .RSSetScissorRects = scissor, .OMSetStencilRef = stencil,
        .SetGraphicsRootDescriptorTable = sampler, .IASetIndexBuffer = indices,
        .DrawIndexedInstanced = draw
    };
    ID3D12GraphicsCommandList list = {&methods};
    ID3D12ResourceVtbl buffer_methods = {.GetGPUVirtualAddress = address};
    ID3D12Resource buffer = {&buffer_methods};
    g.list = &list;
    g.ib = &buffer;
    D3D12_VIEWPORT area = {0,0,1920,1080,0,1};
    D3D12_RECT clip = {0,0,1920,1080};
    D3D12_GPU_DESCRIPTOR_HANDLE table = {1};
    for (unsigned i = 0; i < 4; ++i) {
        if (i == 2) clip.left++;
        if (i == 3) g.scene_index_bound = g.scene_raster_bound = 0;
        band_bind_scene_raster(&area, &clip, 42, table);
        band_draw_indexed(6);
        g.ib_used += 6 * sizeof(u32);
    }
    assert(draws == 4 && bindings == 2 && views == 2 && clips == 3);
    assert(samplers == 2 && stencils == 2);
    table.ptr++;
    band_bind_scene_raster(&area, &clip, 0, table);
    assert(samplers == 3 && stencils == 3 && clips == 3 && views == 2);
    return 0;
}
