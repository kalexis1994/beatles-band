#pragma once
#include "band_downsample_vs.h"
#include "band_downsample_ps.h"
#include "band_display_vs.h"
#include "band_display_ps.h"
#include "band_display_hdr.h"
#include "band_snapshot_cs.h"

// The SDK owns and releases one blob per stage, including error paths.
static HRESULT band_copy_shader_blob(const BYTE *bytes, SIZE_T size, ID3DBlob **output) {
    HRESULT result = D3DCreateBlob(size, output);
    if (SUCCEEDED(result))
        memcpy((*output)->lpVtbl->GetBufferPointer(*output), bytes, size);
    return result;
}

#define band_shader_blob(bytes, output) band_copy_shader_blob(bytes, sizeof(bytes), output)
