// Only the indirect call table routes UITrigger::Trigger and the Hmx::Object
// thunk for RndPropAnim::Handle through these ABI adapters.
#include "ppu_stage_abi.h"

extern "C" uint8_t *vm_base;
extern "C" bool band_owns_stage_trigger(uint32_t object);
extern "C" bool band_suppress_seat_stop(const uint8_t *base, uint32_t object, uint32_t message);
void band_dispatch_ui_trigger(ppu_context *context);
void band_dispatch_prop_anim_message(ppu_context *context);

void band_dispatch_ui_trigger(ppu_context *context) {
    if (!band_owns_stage_trigger(static_cast<uint32_t>(context->gpr[3])))
        func_003BD990(context);
}

void band_dispatch_prop_anim_message(ppu_context *context) {
    const auto object = static_cast<uint32_t>(context->gpr[4]);
    const auto message = static_cast<uint32_t>(context->gpr[5]);
    if (!band_suppress_seat_stop(vm_base, object, message)) {
        func_0095DD30(context);
        return;
    }
    // The lifted handler returns integer zero through the caller's DataNode.
    const auto result = static_cast<uint32_t>(context->gpr[3]);
    vm_write32(result + 4, 0);
    vm_write32(result, 0);
}
