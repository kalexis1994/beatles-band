#pragma once
#include "rsx_dispatch.h"

// NV4097 blend methods store RGB in the low half and alpha in the high
// half. Preserve alpha, and restore all guest state before the next group.
class SceneTextBlend final {
    static constexpr u32 source = 0x0314 / 4;
    static constexpr u32 destination = 0x0318 / 4;
    static constexpr u32 equation = 0x0320 / 4;
    static constexpr u32 texture_remap = 0x1A10 / 4;
    static constexpr u32 one = 1;
    static constexpr u32 source_alpha = 0x0302;
    static constexpr u32 inverse_source_alpha = 0x0303;
    static constexpr u32 add = 0x8006;
    static constexpr u32 reverse_subtract = 0x800B;

    // PSO lookup and compilation happen synchronously inside the draw callback.
    inline static thread_local bool highlighting = false;
    const bool previous_highlight = highlighting;
    rsx_dispatch &state;
    const u32 old_source, old_destination, old_equation, old_remap;

    static u32 with_rgb(u32 original, u32 rgb) {
        return (original & 0xFFFF0000u) | rgb;
    }

public:
    explicit SceneTextBlend(rsx_dispatch &rsx)
        : state(rsx), old_source(rsx.regs[source]), old_destination(rsx.regs[destination]),
          old_equation(rsx.regs[equation]), old_remap(rsx.regs[texture_remap]) {}

    SceneTextBlend(const SceneTextBlend &) = delete;
    SceneTextBlend &operator=(const SceneTextBlend &) = delete;

    static bool active_highlight() { return highlighting; }

    void apply(bool hovered) {
        highlighting = hovered;
        state.regs[source] = with_rgb(old_source, hovered ? source_alpha : one);
        state.regs[destination] = with_rgb(old_destination, hovered ? inverse_source_alpha : one);
        state.regs[equation] = with_rgb(old_equation, hovered ? add : reverse_subtract);
        // Both BC1 menu atlases encode the lettering in RGB against black.
        // Select red for coverage and constant white for the three tint channels.
        if (hovered)
            state.regs[texture_remap] = with_rgb(old_remap, 0x5601);
    }

    ~SceneTextBlend() {
        highlighting = previous_highlight;
        state.regs[source] = old_source;
        state.regs[destination] = old_destination;
        state.regs[equation] = old_equation;
        state.regs[texture_remap] = old_remap;
    }
};
