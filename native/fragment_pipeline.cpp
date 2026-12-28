#include "input_bridge.h"
#include "rsx_dispatch.h"
#include "rsx_fp_decompiler.h"
#include "scene_text_blend.h"
#include "controller_font.h"
#include "shader_translation.h"
#include <cstdio>

extern "C" {
extern uint8_t *vm_base;
u32 cellGcmResolveLocated(int local, u32 offset);
int band_has_depth_view(const rsx_dsp_texture *texture);
bool band_uses_packed_depth(u64 key);
bool band_depth_shader(u64 key, char *output, size_t capacity);
}

namespace {
// Translation runs only on a cache miss. Binding runs on every draw.
thread_local u64 prompt_profile{};
thread_local u64 depth_program{};
thread_local bool read_depth{};

int translate_pixel(const BandShaderOptions *options, const u8 *code, u32 size,
                    char *output, u32 capacity, u32 *constants) {
    return rsx_fp_decompile_buffered_ex(code, size, options->control, options->texture_mask,
                                        output, capacity, constants);
}

u64 controller_profile(const rsx_dsp_texture &texture) {
    if (!vm_base || !band_font_candidate(&texture)) return 0;
    const u32 address = cellGcmResolveLocated(1, texture.offset);
    if (!address || address < texture.offset || address > UINT32_MAX - BAND_FONT_BYTES)
        return 0;
    return band_controller_profile(vm_base + address, BAND_FONT_BYTES);
}
} // namespace

extern "C" void band_read_binding(const rsx_dispatch *rsx, u32 unit, rsx_dsp_texture *out) {
    rsx_dsp_get_texture(rsx, unit, out);
    if (unit == 9 && read_depth && band_has_depth_view(out))
        out->format = RSX_TEX_FMT_DEPTH24_D8 | RSX_TEX_FMT_LINEAR;
}

extern "C" u64 band_fragment_key(const rsx_dispatch *rsx, const u8 *code, u32 size, u64 seed,
                                 u32 sampled_units) {
    read_depth = false;
    depth_program = 0;
    prompt_profile = 0;
    if (SceneTextBlend::active_highlight()) {
        // Keep the hover PSO separate from other draws with the same guest program.
        return rsx_fp_structural_hash(code, size, (seed ^ 0x42414e44484f5652ull) * 0x100000001b3ull);
    }
    rsx_dsp_texture texture{};
    if (sampled_units & 1u) {
        rsx_dsp_get_texture(rsx, 0, &texture);
        prompt_profile = controller_profile(texture);
    }
    if (prompt_profile)
        seed = (seed ^ (0x42414e4400ull ^ prompt_profile)) * 0x100000001b3ull;
    else if (sampled_units & (1u << 9)) {
        rsx_dsp_get_texture(rsx, 9, &texture);
        if (!band_has_depth_view(&texture))
            return rsx_fp_structural_hash(code, size, seed);
        // Keep color and depth views of the same guest program in separate pipelines.
        seed = (seed ^ 0x42414e445a323453ull) * 0x100000001b3ull;
        depth_program = rsx_fp_structural_hash(code, size, seed);
        read_depth = band_uses_packed_depth(depth_program);
        return depth_program;
    }
    return rsx_fp_structural_hash(code, size, seed);
}

extern "C" int band_translate_fragment(void *session, const u8 *code, u32 size, u32 control, u32 cube_mask,
                                       char *out, u32 capacity, u32 *count) {
    const BandShaderOptions options{1, control, cube_mask, 0, 0};
    const int result = band_translate_stage(session, &options, code, size, out, capacity,
                                            count, translate_pixel);
    if (result > 0 && SceneTextBlend::active_highlight()) {
        if (!band_scene_highlight_shader(out, capacity))
            std::fprintf(stderr, "[menu] Unrecognized scene shader, using unscaled coverage\n");
    } else if (result > 0 && prompt_profile) {
        const bool replaced = band_vector_shader(prompt_profile, out, capacity);
        std::fprintf(stderr, "[glyphs] profile=%llu vector=%d\n", static_cast<unsigned long long>(prompt_profile), replaced);
    } else if (result > 0 && depth_program) {
        read_depth = band_depth_shader(depth_program, out, capacity);
    }
    return result;
}
