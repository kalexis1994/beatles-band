#include "port_extension.h"
#include <cstdio>
#include <cstdlib>
#include <string>
#ifdef BAND_PLAYER_SETUP
#include "edat.h"
void band_register_microphones();
#endif

// The template links the generated SPU registry but does not invoke it.
extern "C" {
#ifdef BAND_PLAYER_SETUP
const char* band_profile_language(void);
extern uint8_t *vm_base;
bool band_poll_startup_logos(uint8_t *base);
void band_prepare_songs(decltype(&edat_resolve) reader);
#endif
// Read by the PPU lifter's Multistream queue policy. Keep the depth fixed
// throughout playback so a focus change cannot shift audio relative to video.
#ifdef _WIN32
int band_multistream_four_block_queue = 1;
#else
int band_multistream_four_block_queue = 0;
#endif
extern const char* ppu_vfs_root;
void cellGame_init_from_paramsfo(const char* sfo_path);
void spu_register_all(void);
unsigned spu_workload_count(void);
}

namespace {
void prepare_player_profile(const char*) {
#ifdef BAND_PLAYER_SETUP
    // Sysutil samples the host UI language at startup unless overridden.
    if (const char *language = band_profile_language()) {
#ifdef _WIN32
        _putenv_s("PS3_LANG", language);
#else
        setenv("PS3_LANG", language, 1);
#endif
    }
#endif
}

void initialize_game_services(const char*) {
#ifdef BAND_PLAYER_SETUP
    band_register_microphones();
#endif
    const auto metadata = std::string(ppu_vfs_root) + "/PS3_GAME/PARAM.SFO";
    cellGame_init_from_paramsfo(metadata.c_str());
#ifdef BAND_PLAYER_SETUP
    band_prepare_songs(edat_resolve);
#endif
    spu_register_all();
    const unsigned registrations = spu_workload_count();
    std::fprintf(stderr, "[boot] SPU workload registrations: %u\n", registrations);
    if (registrations == 0) std::exit(EXIT_FAILURE);
}

#ifdef BAND_PLAYER_SETUP
void poll_startup() {
    // Only the frame clock calls this hook. Retire it after the boot sequence.
    static bool complete = false;
    if (!complete) complete = band_poll_startup_logos(vm_base);
}
#else
constexpr auto poll_startup = nullptr;
#endif
const PortExtensionCallbacks callbacks{prepare_player_profile, initialize_game_services, poll_startup, nullptr};
const int registration = port_extension_register(&callbacks);
}
