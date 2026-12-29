// The engine owns the module for the entire process. Its dispatch entries and
// loaded resources remain valid while guest threads may still be running.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include "ppu_recomp.h"
#include "contract.h"

extern "C" {
    const func_entry *function_table = nullptr;
    uint64_t function_table_count = 0;
}
static const BandGameV1 *game = nullptr;
static HMODULE library = nullptr;

extern "C" bool band_attach_game(const wchar_t *path) {
    if (game || !path) return false;
    HMODULE candidate = LoadLibraryExW(path, nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!candidate) return false;
    using Query = const BandGameV1 *(*)();
    const auto query = reinterpret_cast<Query>(GetProcAddress(candidate, "band_game_v1"));
    const auto api = query ? query() : nullptr;
    if (!api || api->size != sizeof(BandGameV1) || api->context_size != sizeof(ppu_context)
        || !api->entries || !api->count || api->count > 1000000 || !api->register_spu || !api->bind_memory) {
        FreeLibrary(candidate);
        return false;
    }
    library = candidate;
    game = api;
    function_table = game->entries;
    function_table_count = game->count;
    return true;
}

extern "C" void band_bind_game_memory(uint8_t *memory) { game->bind_memory(memory); }

extern "C" void spu_register_all() { game->register_spu(); }

extern "C" const uint8_t *band_startup_resource(unsigned id, size_t *length) {
    if (!library || !length || (id != 101 && id != 102)) return nullptr;
    HRSRC resource = FindResourceW(library, MAKEINTRESOURCEW(id), MAKEINTRESOURCEW(10));
    if (!resource) return nullptr;
    *length = SizeofResource(library, resource);
    return static_cast<const uint8_t *>(LockResource(LoadResource(library, resource)));
}
