// The engine owns the module for the entire process. Its dispatch entries and
// loaded resources remain valid while guest threads may still be running.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include "ppu_recomp.h"
#include "contract.h"
#ifdef BAND_SONG_BENCHMARK
#include <vector>
extern "C" void band_note_poll_time(double);

// Mirror the monolithic profiler's TrackWatcherImpl::Poll hook. The module
// owns its read-only table. Only this host's dispatch copy is instrumented.
static void (*original_track_poll)(ppu_context*);
static void observe_track_poll(ppu_context *context) {
    band_note_poll_time(context->fpr[1]);
    original_track_poll(context);
}

static const func_entry *profile_entries(const BandGameV1 &api) {
    static std::vector<func_entry> entries;
    entries.assign(api.entries, api.entries + api.count);
    entries.emplace_back();
    for (auto &entry : entries) {
        if (entry.addr != 0x002D6568 || !entry.func) continue;
        original_track_poll = entry.func;
        entry.func = observe_track_poll;
        return entries.data();
    }
    return nullptr;
}
#endif

extern "C" {
    const func_entry *function_table = nullptr;
    uint64_t function_table_count = 0;
}
static const BandGameV1 *game = nullptr;
static HMODULE library = nullptr;

extern "C" unsigned band_attach_game(const wchar_t *path, const wchar_t *legacy_directory) {
    if (game || !path) return ERROR_INVALID_PARAMETER;
    // Rust owns the private directory and its link for this call only.
    // Never search the working directory, PATH or the game disc.
    DWORD flags = LOAD_LIBRARY_SEARCH_SYSTEM32;
    DLL_DIRECTORY_COOKIE cookie = nullptr;
    if (legacy_directory) {
        cookie = AddDllDirectory(legacy_directory);
        if (!cookie) return GetLastError();
        flags |= LOAD_LIBRARY_SEARCH_USER_DIRS;
    }
    HMODULE candidate = LoadLibraryExW(path, nullptr, flags);
    const DWORD status = candidate ? ERROR_SUCCESS : GetLastError();
    if (cookie) RemoveDllDirectory(cookie);
    if (!candidate) return status;
    using Query = const BandGameV1 *(*)();
    const auto query = reinterpret_cast<Query>(GetProcAddress(candidate, "band_game_v1"));
    const auto api = query ? query() : nullptr;
    if (!api || api->size != sizeof(BandGameV1) || api->context_size != sizeof(ppu_context)
        || !api->entries || !api->count || api->count > 1000000 || !api->register_spu || !api->bind_memory) {
        FreeLibrary(candidate);
        return ERROR_BAD_FORMAT;
    }
#ifdef BAND_SONG_BENCHMARK
    function_table = profile_entries(*api);
    if (!function_table) {
        FreeLibrary(candidate);
        return ERROR_BAD_FORMAT;
    }
#else
    function_table = api->entries;
#endif
    library = candidate;
    game = api;
    function_table_count = game->count;
    return ERROR_SUCCESS;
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
