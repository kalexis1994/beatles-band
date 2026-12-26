#include "port_extension.h"
#include <cstdio>
#include <cstdlib>
#include <string>

// The template links the generated SPU registry but does not invoke it.
extern "C" {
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
void initialize_game_services(const char*) {
    const auto metadata = std::string(ppu_vfs_root) + "/PS3_GAME/PARAM.SFO";
    cellGame_init_from_paramsfo(metadata.c_str());
    spu_register_all();
    const unsigned registrations = spu_workload_count();
    std::fprintf(stderr, "[boot] SPU workload registrations: %u\n", registrations);
    if (registrations == 0) std::exit(EXIT_FAILURE);
}

const PortExtensionCallbacks callbacks{nullptr, initialize_game_services, nullptr, nullptr};
const int registration = port_extension_register(&callbacks);
}
