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
int band_has_depth_view(const rsx_dsp_texture *texture);
bool band_uses_packed_depth(u64 key);
bool band_depth_shader(u64 key, char *output, size_t capacity);
}

namespace {
// Live Draw visits the texture units before computing the buffered key.
// Translation runs only on a cache miss. Binding runs on every draw.
thread_local rsx_dsp_texture unit_zero{};
thread_local u32 prompt_profile{};
thread_local rsx_dsp_texture focus_texture{};
thread_local u64 depth_program{};
thread_local bool read_depth{};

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
    if (unit == 9) {
        focus_texture = *out;
        if (read_depth && band_has_depth_view(out))
            out->format = RSX_TEX_FMT_DEPTH24_D8 | RSX_TEX_FMT_LINEAR;
    }
}

extern "C" u64 band_fragment_key(const u8 *code, u32 size, u64 seed) {
    read_depth = false;
    depth_program = 0;
    if (SceneTextBlend::active_highlight()) {
        // Keep the hover PSO separate from other draws with the same guest program.
        prompt_profile = 0;
        return rsx_fp_structural_hash(code, size, (seed ^ 0x42414e44484f5652ull) * 0x100000001b3ull);
    }
    prompt_profile = controller_font(unit_zero) ? band_active_device() : 0;
    if (prompt_profile)
        seed = (seed ^ (0x42414e4400ull | prompt_profile)) * 0x100000001b3ull;
    else if (band_has_depth_view(&focus_texture)) {
        // Keep color and depth views of the same guest program in separate pipelines.
        seed = (seed ^ 0x42414e445a323453ull) * 0x100000001b3ull;
        depth_program = rsx_fp_structural_hash(code, size, seed);
        read_depth = band_uses_packed_depth(depth_program);
        return depth_program;
    }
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
    } else if (result > 0 && depth_program) {
        read_depth = band_depth_shader(depth_program, out, capacity);
    }
    return result;
}
