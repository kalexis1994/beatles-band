#include "ppu_recomp.h"
#include <stdio.h>

extern "C" {
int band_multistream_four_block_queue = 0;
}

static bool accepts_block(unsigned read, unsigned write) {
    ppu_context ctx = {};
    ctx.gpr[11] = read;
    ctx.gpr[31] = write;
    function_table[0].func(&ctx);
    return (ctx.cr & 4) == 0; // CR7.GT makes the producer wait.
}

static bool handles_delayed_writer(unsigned start) {
    unsigned read = start;
    unsigned write = start;
    // A 15 ms scheduling delay can span three reads at 48 kHz. Exercise
    // both the initial fill and the refill after the writer resumes.
    for (unsigned burst = 0; burst < 2; ++burst) {
        for (unsigned i = 0; i < 8 && accepts_block(read, write); ++i)
            write = (write + 1) % 8;
        for (unsigned i = 0; i < 3; ++i) {
            if (read == write) return false;
            read = (read + 1) % 8;
        }
    }
    return true;
}

int main(void) {
    const uint64_t inputs[] = {0, 35, UINT64_MAX, 0x1234567800000000ULL};
    if (function_table_count != 1 || function_table[0].addr != 0x539400) return 1;
    for (unsigned i = 0; i < sizeof(inputs) / sizeof(inputs[0]); ++i) {
        ppu_context ctx = {0};
        ctx.gpr[3] = inputs[i];
        function_table[0].func(&ctx);
        if (ctx.gpr[3] != inputs[i] + 7) return 2;
    }
    puts("PPU -> C -> Windows x64: 4/4");
    for (int enabled = 0; enabled <= 1; ++enabled) {
        band_multistream_four_block_queue = enabled;
        const unsigned capacity = enabled ? 4 : 2;
        for (unsigned read = 0; read < 8; ++read) {
            if (handles_delayed_writer(read) != (enabled != 0)) return 4;
            for (unsigned distance = 0; distance < 8; ++distance) {
                if (accepts_block(read, (read + distance) % 8) != (distance < capacity))
                    return 3;
            }
        }
    }
    puts("Multistream queue: 128/128");
    return 0;
}
