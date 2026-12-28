// D3D12 adapter for Rust's premultiplied RGBA panel. The SDK already owns
// the upload ring, command list and target in RENDER_TARGET state.
#include "panel_blend.h"
#include <d3dcompiler.h>
#include <wrl/client.h>
#include <cstdio>

namespace {
using Microsoft::WRL::ComPtr;

// Read the existing upload span directly. A root SRV needs no texture copy,
// descriptor heap slots or synchronization with the CPU.
constexpr char shader[] = R"(
ByteAddressBuffer pixels : register(t0);
cbuffer Bounds : register(b0) { uint2 origin; uint width; float opacity; uint scrgb; };
float4 vertex(uint id : SV_VertexID) : SV_Position {
    float2 uv = float2((id << 1) & 2, id & 2);
    return float4(uv * float2(2, -2) + float2(-1, 1), 0, 1);
}
float4 pixel(float4 position : SV_Position) : SV_Target {
    uint2 xy = uint2(position.xy) - origin;
    uint rgba = pixels.Load((xy.y * width + xy.x) * 4);
    float4 color = float4((rgba >> uint4(0, 8, 16, 24)) & 255) * (opacity / 255.0);
    if (scrgb && color.a > 0) {
        float3 encoded = saturate(color.rgb / color.a);
        float3 linearColor = lerp(encoded / 12.92, pow((encoded + .055) / 1.055, 2.4),
                                  step(.04045, encoded));
        color.rgb = linearColor * (203.0 / 80.0) * color.a;
    }
    return color;
}
)";

HRESULT compile(const char *entry, const char *profile, ID3DBlob **code) {
    ComPtr<ID3DBlob> errors;
    const auto result = D3DCompile(shader, sizeof(shader) - 1, "panel", nullptr, nullptr,
                                   entry, profile, 0, 0, code, &errors);
    if (FAILED(result) && errors)
        std::fprintf(stderr, "[panel] %.*s\n", int(errors->GetBufferSize()), static_cast<const char *>(errors->GetBufferPointer()));
    return result;
}

struct BlendPipeline {
    ID3D12Device *owner{};
    DXGI_FORMAT format{};
    ComPtr<ID3D12RootSignature> signature;
    ComPtr<ID3D12PipelineState> state;

    HRESULT create(ID3D12Device *device, DXGI_FORMAT target) {
        owner = device;
        format = target;
        state.Reset();
        signature.Reset();
        D3D12_ROOT_PARAMETER parameters[2]{};
        parameters[0].ParameterType = D3D12_ROOT_PARAMETER_TYPE_SRV;
        parameters[0].ShaderVisibility = D3D12_SHADER_VISIBILITY_PIXEL;
        parameters[1].ParameterType = D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        parameters[1].Constants.Num32BitValues = 5;
        parameters[1].ShaderVisibility = D3D12_SHADER_VISIBILITY_PIXEL;
        D3D12_ROOT_SIGNATURE_DESC root{};
        root.NumParameters = 2;
        root.pParameters = parameters;
        ComPtr<ID3DBlob> binary, vertex, pixel;
        HRESULT result = D3D12SerializeRootSignature(&root, D3D_ROOT_SIGNATURE_VERSION_1, &binary, nullptr);
        if (FAILED(result)) return result;
        result = device->CreateRootSignature(0, binary->GetBufferPointer(), binary->GetBufferSize(),
                                              IID_PPV_ARGS(&signature));
        if (FAILED(result)) return result;
        result = compile("vertex", "vs_5_0", &vertex);
        if (FAILED(result)) return result;
        result = compile("pixel", "ps_5_0", &pixel);
        if (FAILED(result)) return result;

        D3D12_GRAPHICS_PIPELINE_STATE_DESC desc{};
        desc.pRootSignature = signature.Get();
        desc.VS = {vertex->GetBufferPointer(), vertex->GetBufferSize()};
        desc.PS = {pixel->GetBufferPointer(), pixel->GetBufferSize()};
        auto &blend = desc.BlendState.RenderTarget[0];
        blend.BlendEnable = TRUE;
        blend.SrcBlend = blend.SrcBlendAlpha = D3D12_BLEND_ONE;
        blend.DestBlend = blend.DestBlendAlpha = D3D12_BLEND_INV_SRC_ALPHA;
        blend.BlendOp = blend.BlendOpAlpha = D3D12_BLEND_OP_ADD;
        blend.RenderTargetWriteMask = D3D12_COLOR_WRITE_ENABLE_ALL;
        desc.RasterizerState.FillMode = D3D12_FILL_MODE_SOLID;
        desc.RasterizerState.CullMode = D3D12_CULL_MODE_NONE;
        desc.RasterizerState.DepthClipEnable = TRUE;
        desc.SampleMask = UINT_MAX;
        desc.PrimitiveTopologyType = D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
        desc.NumRenderTargets = 1;
        desc.RTVFormats[0] = target;
        desc.SampleDesc.Count = 1;
        return device->CreateGraphicsPipelineState(&desc, IID_PPV_ARGS(&state));
    }
};
} // namespace

extern "C" int band_blend_panel(ID3D12Device *device, ID3D12GraphicsCommandList *list,
                                 D3D12_CPU_DESCRIPTOR_HANDLE target, DXGI_FORMAT format,
                                 D3D12_GPU_VIRTUAL_ADDRESS pixels, PanelBounds panel, float opacity, unsigned scrgb) {
    // The flip thread retains these COM objects across submissions.
    thread_local BlendPipeline pipelines[2];
    auto &pipeline = pipelines[format == DXGI_FORMAT_R16G16B16A16_FLOAT];
    if (pipeline.owner != device || pipeline.format != format) {
        const HRESULT result = pipeline.create(device, format);
        if (FAILED(result))
            std::fprintf(stderr, "[panel] Cannot create blend pipeline (0x%08lx)\n", result);
    }
    if (!pipeline.state) return 0;
    const D3D12_VIEWPORT viewport{float(panel.left), float(panel.top), float(panel.width),
                                  float(panel.height), 0.f, 1.f};
    const D3D12_RECT clip{LONG(panel.left), LONG(panel.top), LONG(panel.left + panel.width),
                          LONG(panel.top + panel.height)};
    list->OMSetRenderTargets(1, &target, FALSE, nullptr);
    list->SetGraphicsRootSignature(pipeline.signature.Get());
    list->SetPipelineState(pipeline.state.Get());
    list->SetGraphicsRootShaderResourceView(0, pixels);
    list->SetGraphicsRoot32BitConstants(1, 3, &panel, 0);
    list->SetGraphicsRoot32BitConstants(1, 1, &opacity, 3);
    list->SetGraphicsRoot32BitConstants(1, 1, &scrgb, 4);
    list->RSSetViewports(1, &viewport);
    list->RSSetScissorRects(1, &clip);
    list->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    list->DrawInstanced(3, 1, 0, 0);
    return 1;
}
