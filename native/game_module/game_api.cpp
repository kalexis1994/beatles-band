#include "ppu_recomp.h"
#include "contract.h"

extern "C" void spu_register_all();
extern "C" void band_bind_guest_memory(uint8_t *);
extern "C" __declspec(dllexport) const BandGameV1 *band_game_v1() {
    static const BandGameV1 api{sizeof(BandGameV1), sizeof(ppu_context),
                                function_table_count, function_table, spu_register_all, band_bind_guest_memory};
    return &api;
}
