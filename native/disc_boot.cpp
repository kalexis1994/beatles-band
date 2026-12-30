// The SDK keeps its TLS template and memory reservations private to the loader.
// Build it once in this translation unit without editing the SDK checkout.
#include "ppu_loader.cpp"

#ifdef _WIN32
using PpuTransfer = void (*)(void*);
extern "C" PpuTransfer *band_ppu_transfer_slot() { return &g_trampoline_fn; }
extern "C" void band_bind_game_memory(uint8_t *memory);
#endif

extern "C" const uint8_t *band_startup_resource(unsigned id, size_t *length);
extern "C" uint32_t band_load_disc(uint8_t *base, size_t length, decltype(&band_startup_resource) read);

extern "C" uint32_t band_load_program(const char *source) {
#ifdef _WIN32
    band_bind_game_memory(vm_base);
#endif
    if (strcmp(source, "--disc") != 0)
        return ppu_load_elf(source);

    // The Windows scaffold reserves the entire guest address space and sets
    // ppu_vm_size to zero for demand commitment. Limit the borrow to the image.
    constexpr size_t image_end = 0xd6e8b8;
    const auto entry = band_load_disc(vm_base, ppu_vm_size ? ppu_vm_size : image_end, band_startup_resource);
    if (!entry) {
        fprintf(stderr, "[startup] Unsupported disc or invalid startup tables\n");
        return 0;
    }
    g_ppu_image_ranges = {{0x10000, 0xaafbe0}, {0xab0000, image_end}};
    sys_memory_set_image_query(ppu_image_overlap_end);
    g_tls_vaddr = 0xba03b8;
    g_tls_filesz = 8;
    g_tls_memsz = 348;
    g_ppu_primary_priority = 1001;
    return entry;
}
