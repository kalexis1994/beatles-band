#include "input_bridge.h"
#include "rsx_dispatch.h"
#include "rsx_fp_decompiler.h"
#include "scene_text_blend.h"
#include <cstdio>
#include <cstring>
#include <vector>

extern "C" {
extern uint8_t *vm_base;
u32 cellGcmResolveLocated(int local, u32 offset);
}

namespace {
// Live Draw visits unit zero before computing the buffered fragment key.
// Snapshot the device with the key so input events cannot change it during translation.
thread_local rsx_dsp_texture unit_zero{};
thread_local u32 prompt_profile{};

bool controller_font(const rsx_dsp_texture &texture) {
    constexpr u32 bytes = 512 * 512;
    if (!vm_base || !texture.enabled || texture.location != 0 || texture.cubemap ||
        texture.format != 0x88 || texture.width != 512 || texture.height != 512 ||
        texture.mipmaps != 6 || texture.remap != 0xaae4 || texture.offset > 0x10000000 - bytes)
        return false;
    const u32 address = cellGcmResolveLocated(1, texture.offset);
    if (!address || address < texture.offset || address > UINT32_MAX - bytes)
        return false;
    // BLES00532. The VRAM offset changes as the game loads scenes.
    const auto *source = vm_base + address;
    // Compare with the verified copy on later draws. Never trust an address
    // alone, since the game may recycle it for another font.
    static thread_local std::vector<u8> verified;

    if (!verified.empty())
        return std::memcmp(source, verified.data(), bytes) == 0;
    u64 hash = 0xcbf29ce484222325ull;
    for (u32 i = 0; i < bytes; ++i)
        hash = (hash ^ source[i]) * 0x100000001b3ull;
    if (hash != 0xa6a350b9934155b4ull)
        return false;
    verified.assign(source, source + bytes);
    return true;
}
} // namespace

extern "C" void band_read_binding(const rsx_dispatch *rsx, u32 unit, rsx_dsp_texture *out) {
    rsx_dsp_get_texture(rsx, unit, out);
    if (unit == 0)
        unit_zero = *out;
}

extern "C" u64 band_fragment_key(const u8 *code, u32 size, u64 seed) {
    if (SceneTextBlend::active_highlight()) {
        // Keep the hover PSO separate from other draws with the same guest program.
        prompt_profile = 0;
        return rsx_fp_structural_hash(code, size, (seed ^ 0x42414e44484f5652ull) * 0x100000001b3ull);
    }
    prompt_profile = controller_font(unit_zero) ? band_active_device() : 0;
    if (prompt_profile)
        seed = (seed ^ (0x42414e4400ull | prompt_profile)) * 0x100000001b3ull;
    return rsx_fp_structural_hash(code, size, seed);
}

extern "C" int band_translate_fragment(const u8 *code, u32 size, u32 control, u32 cube_mask,
                                       char *out, u32 capacity, u32 *count) {
    const int result =
        rsx_fp_decompile_buffered_ex(code, size, control, cube_mask, out, capacity, count);
    if (result > 0 && SceneTextBlend::active_highlight()) {
        if (!band_scene_highlight_shader(out, capacity))
            std::fprintf(stderr, "[menu] Unrecognized scene shader, using unscaled coverage\n");
    } else if (result > 0 && prompt_profile) {
        const bool replaced = band_vector_shader(prompt_profile, out, capacity);
        std::fprintf(stderr, "[glyphs] profile=%u vector=%d\n", prompt_profile, replaced);
    }
    return result;
}
