#pragma once
#include <stdint.h>

typedef struct BandPresentation {
    uint64_t serial;
    uint32_t frame, request, buffer;
} BandPresentation;
_Static_assert(sizeof(BandPresentation) == 24, "Presentation ABI mismatch");
extern uint32_t band_is_repeat(BandPresentation current);
extern void band_record_present(BandPresentation current);
