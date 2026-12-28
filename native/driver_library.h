#pragma once

// The renderer thread owns one library per device. Only D3D12 interprets
// its contents. A rejected archive is retried once as an empty library.
extern void *band_open_driver_archive(_Bool (*restore)(const u8 *, size_t));
extern _Bool band_save_driver_archive(void *, size_t, _Bool (*serialize)(u8 *, size_t));
extern void band_close_driver_archive(void *);

static _Bool band_restore_library(const u8 *bytes, size_t size) {
    ID3D12Device1 *device = NULL;
    ID3DBlob *backing = NULL;
    ID3D12PipelineLibrary *library = NULL;
    HRESULT hr = S_OK;
    if (FAILED(g.dev->lpVtbl->QueryInterface(g.dev, &IID_ID3D12Device1, (void **)&device)))
        return 0;

    // CreatePipelineLibrary borrows the bytes for the library's lifetime.
    // Attach the backing blob to the COM object, including driver-held refs.
    if (size) {
        hr = D3DCreateBlob(size, &backing);
        if (SUCCEEDED(hr)) memcpy(backing->lpVtbl->GetBufferPointer(backing), bytes, size);
    }
    if (SUCCEEDED(hr))
        hr = device->lpVtbl->CreatePipelineLibrary(device,
            backing ? backing->lpVtbl->GetBufferPointer(backing) : NULL, size,
            &IID_ID3D12PipelineLibrary, (void **)&library);
    device->lpVtbl->Release(device);
    if (backing) {
        static const GUID storage_id = {0x403bf59a,0x735f,0x4bf2,{0xb7,0xce,0xa6,0x05,0x25,0x91,0x84,0x07}};
        if (SUCCEEDED(hr))
            hr = library->lpVtbl->SetPrivateDataInterface(library, &storage_id, (IUnknown *)backing);
        if (FAILED(hr) && library) library->lpVtbl->Release(library);
        backing->lpVtbl->Release(backing);
    }
    if (FAILED(hr)) {
        fprintf(stderr, "[pipelines] driver library %s hr=0x%08lX\n",
                size ? "rejected" : "unavailable", (unsigned long)hr);
        return 0;
    }
    g.driver_library = library;
    return 1;
}

static _Bool band_serialize_library(u8 *bytes, size_t size) {
    return SUCCEEDED(g.driver_library->lpVtbl->Serialize(g.driver_library, bytes, size));
}

static void band_save_library(void) {
    size_t size;
    if (!g.driver_library || !g.driver_archive || !g.library_additions) return;
    size = g.driver_library->lpVtbl->GetSerializedSize(g.driver_library);
    if (band_save_driver_archive(g.driver_archive, size, band_serialize_library)) {
        fprintf(stderr, "[pipelines] driver_saved=%u bytes=%zu\n", g.library_additions, size);
        g.library_additions = 0;
    }
}

static void band_release_library(void) {
    band_save_library();
    if (g.driver_library) g.driver_library->lpVtbl->Release(g.driver_library);
    band_close_driver_archive(g.driver_archive);
    g.driver_library = NULL;
    g.driver_archive = NULL;
}

static _Bool band_preparing_new_pipelines(void) {
    return g.library_creations || g.stage_compiles;
}

static HRESULT band_graphics_pipeline(const D3D12_GRAPHICS_PIPELINE_STATE_DESC *desc,
        const render_state_t *state, const rsx_vertex_layout_plan *layout,
        int packed, ID3D12PipelineState **out) {
    ID3D12PipelineLibrary *library = g.driver_library;
    HRESULT hr;
    WCHAR name[64];
    if (library) {
        // Device lookup validates the complete descriptor. The name separates
        // compiler outputs, render state and both input layout modes.
        const u64 seed = 1469598103934665603ull;
        const u64 vs = fnv1a(desc->VS.pShaderBytecode, (u32)desc->VS.BytecodeLength, seed);
        const u64 ps = fnv1a(desc->PS.pShaderBytecode, (u32)desc->PS.BytecodeLength, seed);
        const u64 key = ld_hash_structural_render_state(state, seed);
        swprintf(name, 64, L"%016llx%016llx%016llx-%05x-%u", (unsigned long long)vs,
            (unsigned long long)ps, (unsigned long long)key, layout ? layout->mask : 0x10000u,
            (unsigned)packed);
        if (SUCCEEDED(library->lpVtbl->LoadGraphicsPipeline(library, name, desc,
                &IID_ID3D12PipelineState, (void **)out))) {
            ++g.library_hits;
            return S_OK;
        }
    }
    ++g.library_creations;
    hr = g.dev->lpVtbl->CreateGraphicsPipelineState(g.dev, desc,
        &IID_ID3D12PipelineState, (void **)out);
    if (SUCCEEDED(hr) && library) {
        HRESULT stored = library->lpVtbl->StorePipeline(library, name, *out);
        if (SUCCEEDED(stored)) ++g.library_additions;
        else if (!g.library_errors++)
            fprintf(stderr, "[pipelines] driver store failed hr=0x%08lX\n", (unsigned long)stored);
    }
    return hr;
}
