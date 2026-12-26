#include "rsx_dispatch.h"
#include "rsx_live_draw.h"
#include "scene_text_blend.h"
#include <cstring>

extern "C" {
extern u8 *vm_base;
u32 cellGcmResolveLocated(int local, u32 offset);
u32 cellGcmResolveIO(u32 offset);
}

namespace {
// BLES00532 uses four vertices per glyph, either streamed from main memory
// or packed in local memory. The two layouts have different UV encodings.
enum class HoverStyle : u32 { Original, Highlight, Idle, SceneHighlight, SceneIdle };
struct LabelTransform {
    float model[3][4];
    float clip[3][4];
    float viewport[4];
    float tint[4];
    u32 font_width;
    u32 vertex_stride;
};

extern "C" u32 band_menu_label(LabelTransform *, const u8 *vertices, size_t bytes,
                               const u8 *font, size_t font_bytes);

struct MenuPass {
    rsx_dispatch *state{};
    rsx_dispatch_sink original{};
    u32 indices{};
};
// Live Draw owns one dispatcher and serializes its sink calls.
MenuPass pass;

extern "C" void band_draw_selector(u32 buffer);

void present_scene(void *user, const rsx_dispatch *state, u32 arg) {
    band_draw_selector(arg & 7u);
    pass.original.flip(user, state, arg);
}

void observe_indices(void *user, const rsx_dispatch *state, u32 first, u32 count) {
    if (pass.indices <= 3072 && first == pass.indices && count <= 3072 - pass.indices)
        pass.indices += count;
    else
        pass.indices = 3073;
    pass.original.draw_index_array(user, state, first, count);
}

u32 observe_label(rsx_dispatch *state, u32 count, LabelTransform &draw) {
    if (!vm_base || count < 6 || count > 3072 || count % 6 || rsx_dsp_vertex_data_base_index(state))
        return 0;
    rsx_dsp_vertex_attr pos{}, uv{};
    rsx_dsp_get_vertex_attr(state, 0, &pos);
    rsx_dsp_get_vertex_attr(state, 8, &uv);
    if (pos.type != 2 || pos.size != 3 || uv.size != 2 || uv.location != pos.location ||
        uv.stride != pos.stride)
        return 0;
    const bool streamed = pos.location == 1 && pos.stride == 80 && uv.type == 2 &&
                          uv.offset == pos.offset + 48;
    const bool packed = pos.location == 0 && pos.stride == 36 && uv.type == 3 &&
                        uv.offset == pos.offset + 12;
    if (!streamed && !packed)
        return 0;
    rsx_dsp_texture font{};
    rsx_dsp_get_texture(state, 0, &font);
    constexpr u32 font_bytes = 65536;
    if (!font.enabled || font.location || font.cubemap ||
        (font.format != 0x88 && font.format != 0x86) ||
        (font.width != 512 && font.width != 1024) || font.width != font.height ||
        font.offset > 0x10000000 - font_bytes)
        return 0;
    const auto texture = cellGcmResolveLocated(1, font.offset);
    const u32 bytes = count / 6 * 4 * pos.stride;
    const auto offset =
        rsx_dsp_resolve_vertex_offset(rsx_dsp_vertex_data_base_offset(state), pos.offset);
    if (offset > 0x10000000 - bytes)
        return 0;
    const auto resolve = [packed](u32 vertex) {
        return packed ? cellGcmResolveLocated(1, vertex) : cellGcmResolveIO(vertex);
    };
    const auto address = resolve(offset);
    // The bounded span can cross at most one 1 MiB IO page boundary.
    if (!address || address > UINT32_MAX - bytes || !texture || texture < font.offset ||
        texture > UINT32_MAX - font_bytes ||
        resolve(offset + bytes - 1) != address + bytes - 1)
        return 0;
    rsx_dsp_viewport viewport{};
    rsx_dsp_get_viewport(state, &viewport);
    if (!viewport.w || !viewport.h)
        return 0;
    std::memcpy(draw.model, state->constants[92], sizeof(draw.model));
    std::memcpy(draw.clip, state->constants[4], 2 * sizeof(draw.clip[0]));
    std::memcpy(draw.clip[2], state->constants[7], sizeof(draw.clip[2]));
    std::memcpy(draw.tint, state->constants[0], sizeof(draw.tint));
    for (int axis = 0; axis < 2; ++axis) {
        const float extent = static_cast<float>(axis ? viewport.h : viewport.w);
        draw.viewport[axis] = viewport.scale[axis] / extent;
        draw.viewport[axis + 2] = viewport.translate[axis] / extent;
    }
    draw.font_width = font.width;
    draw.vertex_stride = pos.stride;
    return band_menu_label(&draw, vm_base + address, bytes, vm_base + texture, font_bytes);
}

void draw_menu_group(void *user, const rsx_dispatch *state) {
    LabelTransform draw{};
    const auto style = static_cast<HoverStyle>(observe_label(pass.state, pass.indices, draw));
    pass.indices = 0;
    if (style == HoverStyle::Original) {
        pass.original.end(user, state);
        return;
    }
    auto &constants = pass.state->constants;
    const u32 sx = constants[92][0], sz = constants[94][2];
    u32 tint[4];
    std::memcpy(tint, constants[0], sizeof(tint));
    // Stabilize only the drawn group. Native UI objects own hit testing.
    std::memcpy(&constants[92][0], &draw.model[0][0], sizeof(sx));
    std::memcpy(&constants[94][2], &draw.model[2][2], sizeof(sz));
    constexpr float idle[] = {0.8667f, 0.8667f, 0.8667f};
    constexpr float yellow[] = {0.9412f, 0.9412f, 0.f};
    const bool hovered = style == HoverStyle::Highlight || style == HoverStyle::SceneHighlight;
    std::memcpy(constants[0], hovered ? yellow : idle, sizeof(yellow));
    if (style == HoverStyle::SceneHighlight || style == HoverStyle::SceneIdle) {
        SceneTextBlend blend(*pass.state);
        blend.apply(hovered);
        pass.original.end(user, state);
    } else {
        pass.original.end(user, state);
    }
    constants[92][0] = sx;
    constants[94][2] = sz;
    std::memcpy(constants[0], tint, sizeof(tint));
}
} // namespace

extern "C" void band_init_menu_draw(rsx_dispatch *state, const rsx_dispatch_sink *sink) {
    pass = {state, *sink};
    auto adapter = *sink;
    if (sink->flip)
        adapter.flip = present_scene;
    adapter.draw_index_array = observe_indices;
    adapter.end = draw_menu_group;
    rsx_dispatch_init(state, &adapter);
}
