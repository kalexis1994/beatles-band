// Differential test against the SDK's scalar SPU implementation. No disc needed.
#include "mixer_samples.h"
#include <stdio.h>

static uint32_t next_bits(uint32_t *state) {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    return *state;
}

static int compare_samples(u128 a, u128 b, u128 c) {
    const u128 actual[] = {spu_fa(a,b), spu_fs(a,b), spu_fm(a,b),
                           spu_fma(a,b,c), spu_fms(a,b,c), spu_fnms(a,b,c)};
    const u128 expected[] = {spu__fa_s(a,b), spu__fs_s(a,b), spu__fm_s(a,b),
                             spu__fma_s(a,b,c), spu__fms_s(a,b,c), spu__fnms_s(a,b,c)};
    for (unsigned op = 0; op < 6; ++op) {
        for (unsigned lane = 0; lane < 4; ++lane) {
            if (actual[op]._u32[lane] == expected[op]._u32[lane]) continue;
            fprintf(stderr, "op %u lane %u: %08x %08x %08x got %08x expected %08x\n",
                    op, lane, a._u32[lane], b._u32[lane], c._u32[lane],
                    actual[op]._u32[lane], expected[op]._u32[lane]);
            return 1;
        }
    }
    return 0;
}

int main(void) {
    const uint32_t edges[] = {
        0, 0x80000000, 1, 0x807fffff, 0x00800000, 0x80800000, 0x3f800000,
        0xbf800000, 0x3f800001, 0x7f7ffffe, 0x7f7fffff, 0x7f800000, 0xffffffff
    };
    const unsigned count = sizeof edges / sizeof *edges;
    uint32_t state = 17;
    u128 a, b, c;
    for (unsigned i = 0; i < 100000; ++i) {
        for (unsigned lane = 0; lane < 4; ++lane) {
            a._u32[lane] = next_bits(&state);
            b._u32[lane] = next_bits(&state);
            c._u32[lane] = next_bits(&state);
        }
        if (i < count * count * count) {
            a._u32[0] = edges[i % count];
            b._u32[0] = edges[i / count % count];
            c._u32[0] = edges[i / count / count];
        }
        if (compare_samples(a, b, c)) return 1;
    }
    puts("Mixer arithmetic: 2400000 matching lane results");
    return 0;
}
