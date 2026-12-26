// Only the indirect call table routes UITrigger::Trigger through this ABI
// adapter. The lifted function is unchanged and still owns animation playback.
#include "ppu_stage_abi.h"

extern "C" bool band_owns_stage_trigger(uint32_t object);
void band_dispatch_ui_trigger(ppu_context *context);

void band_dispatch_ui_trigger(ppu_context *context) {
    if (!band_owns_stage_trigger(static_cast<uint32_t>(context->gpr[3])))
        func_003BD990(context);
}
