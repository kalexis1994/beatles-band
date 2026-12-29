#include <stdint.h>

// Generated PPU units declare a direct pointer for vector loads. The host
// reserves one arena at startup and owns it for the entire process.
uint8_t *vm_base;

void band_bind_guest_memory(uint8_t *memory) {
    vm_base = memory;
}
