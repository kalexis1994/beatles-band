// Only marshal the PPU integer registers. Rust owns device and capture state.
#include "ppu_stage_abi.h"

extern "C" {
extern uint8_t *vm_base;
void ps3_hle_register_ctx(uint32_t, const char *, void (*)(ppu_context *));
int32_t band_microphone_call(uint8_t *, uint32_t, uint64_t, uint32_t, uint32_t);
}

namespace {
template <uint32_t Nid> void dispatch(ppu_context *ctx) {
    ctx->gpr[3] = static_cast<int64_t>(band_microphone_call(
        vm_base, Nid, ctx->gpr[3], static_cast<uint32_t>(ctx->gpr[4]),
        static_cast<uint32_t>(ctx->gpr[5])));
}
}

void band_register_microphones() {
#define MIC_ENTRY(nid, name) ps3_hle_register_ctx(nid, #name, dispatch<nid>)
    MIC_ENTRY(0xeb6c50fb, cellAudioInSetDeviceMode);
    MIC_ENTRY(0x65bf9ea3, cellAudioInGetAvailableDeviceInfo);
    MIC_ENTRY(0xeb6fcff1, cellAudioInRegisterDevice);
    MIC_ENTRY(0xfa6bcc17, cellAudioInUnregisterDevice);
    MIC_ENTRY(0x8325e02d, cellMicInit);
    MIC_ENTRY(0xc6328caa, cellMicEnd);
    MIC_ENTRY(0x05709bbf, cellMicOpenEx);
    MIC_ENTRY(0x8d229f8e, cellMicClose);
    MIC_ENTRY(0xdd724314, cellMicStart);
    MIC_ENTRY(0xfcfaf246, cellMicStop);
    MIC_ENTRY(0x4e0b69ee, cellMicGetFormatRaw);
    MIC_ENTRY(0x72165a7f, cellMicReadRaw);
    MIC_ENTRY(0xb2c16321, cellMicSetDeviceAttr);
    MIC_ENTRY(0x1b42101b, cellMicIsAttached);
    MIC_ENTRY(0x186cb1fb, cellMicIsOpen);
    MIC_ENTRY(0xa52d2ae4, cellMicGetType);
#undef MIC_ENTRY
}
