#pragma once
#include <cstdint>
#include "ps3emu/guest_call.h"

// Share the checked callback ABI between input and panel presentation.
inline bool call_guest(uint32_t entry, uint32_t toc, uint64_t a0, uint64_t a1, uint64_t a2,
                       uint64_t a3, uint64_t *result) {
    return ppu_guest_call_ct_checked(entry, toc, a0, a1, a2, a3, 0, 0, 0, 0, result) != 0;
}
