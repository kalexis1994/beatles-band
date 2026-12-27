// Only the indirect call table routes UITrigger::Trigger and the Hmx::Object
// thunks for RndPropAnim::Handle and RndTransAnim::Handle through these adapters.
#include "ppu_stage_abi.h"

extern "C" uint8_t *vm_base;
extern "C" bool band_owns_stage_trigger(const uint8_t *base, uint32_t object);
extern "C" bool band_suppress_stage_animation(const uint8_t *base, uint32_t object, uint32_t message);
void band_dispatch_ui_trigger(ppu_context *context);
void band_dispatch_prop_anim_message(ppu_context *context);
void band_dispatch_trans_anim_message(ppu_context *context);

void band_dispatch_ui_trigger(ppu_context *context) {
    if (!band_owns_stage_trigger(vm_base, static_cast<uint32_t>(context->gpr[3])))
        func_003BD990(context);
}

static bool handled_stage_animation(ppu_context *context) {
    const auto object = static_cast<uint32_t>(context->gpr[4]);
    const auto message = static_cast<uint32_t>(context->gpr[5]);
    if (!band_suppress_stage_animation(vm_base, object, message))
        return false;
    // The lifted handler returns integer zero through the caller's DataNode.
    const auto result = static_cast<uint32_t>(context->gpr[3]);
    vm_write32(result + 4, 0);
    vm_write32(result, 0);
    return true;
}

void band_dispatch_prop_anim_message(ppu_context *context) {
    if (!handled_stage_animation(context))
        func_0095DD30(context);
}

void band_dispatch_trans_anim_message(ppu_context *context) {
    if (!handled_stage_animation(context))
        func_009661A8(context);
}
