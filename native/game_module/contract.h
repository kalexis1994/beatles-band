#pragma once
#include <stdint.h>

// Change the export name and module directory together on ABI changes.
// The table and callbacks live for the process lifetime. Each trampoline
// slot is owned by the engine thread on which the accessor was called.
struct BandGameV1 {
    uint32_t size;
    uint32_t context_size;
    uint64_t count;
    const func_entry *entries;
    void (*register_spu)();
    void (*bind_memory)(uint8_t *);
};
