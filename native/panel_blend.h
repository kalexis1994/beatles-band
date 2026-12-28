#pragma once
#include "selector_panel.h"
#include <d3d12.h>

#ifdef __cplusplus
extern "C" {
#endif
int band_blend_panel(ID3D12Device *device, ID3D12GraphicsCommandList *list,
                     D3D12_CPU_DESCRIPTOR_HANDLE target, DXGI_FORMAT format,
                     D3D12_GPU_VIRTUAL_ADDRESS pixels, PanelBounds panel,
                     PanelBounds destination, float opacity, unsigned scrgb);
#ifdef __cplusplus
}
#endif
