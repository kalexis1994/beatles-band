#include "ppu_stage_abi.h"
#include "input_bridge.h"
#include "ppu_ui_call.h"

extern "C" uint8_t *vm_base;
extern "C" bool band_owns_instrument_label(const uint8_t *base, uint32_t label);
void band_draw_panel_directory(ppu_context *context);
void band_draw_options_button(ppu_context *context);
void band_queue_label_text(ppu_context *context);
extern "C" bool band_draw_control_settings(uint8_t *base, uint32_t button, GuestCall call);
extern "C" uint64_t band_control_header(uint8_t *base, uint32_t directory, uint64_t restore);

void band_draw_options_button(ppu_context *context) {
    if (!band_draw_control_settings(vm_base, static_cast<uint32_t>(context->gpr[3]), call_guest))
        func_001DB1B8(context);
}

// PanelDir::DrawShowing receives the directory in r3. Keep the native
// draw call and its camera and child traversal intact for every panel.
void band_draw_panel_directory(ppu_context *context) {
    const uint32_t directory = static_cast<uint32_t>(context->gpr[3]);
    band_prepare_stage_panel(vm_base, directory, call_guest);
    const uint64_t header = band_control_header(vm_base, directory, 0);
    func_0038A9D0(context);
    if (header)
        band_control_header(vm_base, directory, header);
}

void band_queue_label_text(ppu_context *context) {
    if (!band_owns_instrument_label(vm_base, static_cast<uint32_t>(context->gpr[3])))
        func_001EBA80(context);
}
