#include "spu_context.h"

// Keep the pending SPU transfer in the runtime's thread-local slot even
// during callbacks into the lifted module.
typedef void (*BandSpuTransfer)(spu_context *);
BandSpuTransfer *band_spu_transfer_slot(void) {
    return &g_spu_trampoline_fn;
}
