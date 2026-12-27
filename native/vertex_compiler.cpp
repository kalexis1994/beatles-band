// Optional Windows SDK compiler. The renderer owns this interface and
// releases it before unloading the DLL. No DXC objects enter the SDK cache.
#include <windows.h>
#include <d3d12.h>
#include <d3dcompiler.h>
#include <wrl/client.h>
#if defined(BAND_DXC_PATH) && __has_include(<dxcapi.h>)
#include <dxcapi.h>
#include <new>

using Microsoft::WRL::ComPtr;
struct VertexCompiler {
    HMODULE library;
    ComPtr<IDxcCompiler3> compiler;
    ~VertexCompiler() {
        compiler.Reset();
        FreeLibrary(library);
    }
};

extern "C" VertexCompiler *band_open_vertex_compiler(ID3D12Device *device) {
    D3D12_FEATURE_DATA_SHADER_MODEL model{D3D_SHADER_MODEL_6_0};
    if (FAILED(device->CheckFeatureSupport(D3D12_FEATURE_SHADER_MODEL, &model, sizeof(model))) ||
        model.HighestShaderModel < D3D_SHADER_MODEL_6_0) return nullptr;

    HMODULE library = LoadLibraryExW(BAND_DXC_PATH, nullptr,
        LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!library) return nullptr;
    auto create = reinterpret_cast<DxcCreateInstanceProc>(GetProcAddress(library, "DxcCreateInstance"));
    auto *session = new (std::nothrow) VertexCompiler{library, {}};
    if (!session) {
        FreeLibrary(library);
        return nullptr;
    }
    if (!create || FAILED(create(CLSID_DxcCompiler, IID_PPV_ARGS(&session->compiler)))) {
        delete session;
        return nullptr;
    }
    return session;
}

extern "C" void band_close_vertex_compiler(VertexCompiler *session) {
    delete session;
}

extern "C" ID3DBlob *band_compile_stage(VertexCompiler *session, const char *source, size_t length, int vertex) {
    const DxcBuffer buffer{source, length, DXC_CP_UTF8};
    // Preserve the vector ternaries produced for the guest instruction set.
    const wchar_t *args[] = {L"-E", L"main", L"-T", vertex ? L"vs_6_0" : L"ps_6_0", L"-HV", L"2018"};
    ComPtr<IDxcResult> result;
    HRESULT status = E_FAIL;
    if (FAILED(session->compiler->Compile(&buffer, args, ARRAYSIZE(args), nullptr,
                                           IID_PPV_ARGS(&result))) ||
        FAILED(result->GetStatus(&status)) || FAILED(status)) return nullptr;
    ComPtr<IDxcBlob> shader;
    if (FAILED(result->GetResult(&shader)) || !shader) return nullptr;
    const auto size = shader->GetBufferSize();
    ComPtr<ID3DBlob> blob;
    if (FAILED(D3DCreateBlob(size, &blob))) return nullptr;
    memcpy(blob->GetBufferPointer(), shader->GetBufferPointer(), size);
    return blob.Detach();
}
#else
extern "C" void *band_open_vertex_compiler(ID3D12Device *) { return nullptr; }
extern "C" void band_close_vertex_compiler(void *) {}
extern "C" ID3DBlob *band_compile_stage(void *, const char *, size_t, int) { return nullptr; }
#endif
