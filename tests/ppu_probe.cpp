#include "ppu_recomp.h"
#include <stdio.h>

int main(void) {
    const uint64_t inputs[] = {0, 35, UINT64_MAX, 0x1234567800000000ULL};
    if (function_table_count != 1 || function_table[0].addr != 0x10000) return 1;
    for (unsigned i = 0; i < sizeof(inputs) / sizeof(inputs[0]); ++i) {
        ppu_context ctx = {0};
        ctx.gpr[3] = inputs[i];
        function_table[0].func(&ctx);
        if (ctx.gpr[3] != inputs[i] + 7) return 2;
    }
    puts("PPU -> C -> Windows x64: 4/4");
    return 0;
}
