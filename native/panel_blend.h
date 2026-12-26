#pragma once
#include <stdint.h>
#include <d3d12.h>

#ifdef __cplusplus
extern "C" {
#endif
typedef struct PanelBounds {
    uint32_t left, top, width, height;
} PanelBounds;

PanelBounds band_selector_bounds(void);
int band_blend_panel(ID3D12Device *device, ID3D12GraphicsCommandList *list,
                     D3D12_CPU_DESCRIPTOR_HANDLE target, DXGI_FORMAT format,
                     D3D12_GPU_VIRTUAL_ADDRESS pixels, PanelBounds panel, float opacity);
#ifdef __cplusplus
}
#endif
