#pragma once
#include <cstddef>
#include <cstdint>

// Rust owns bindings, active-device selection, and SVG rasterization.
extern "C" {
void band_control_event(uint16_t key, bool pressed);
void band_scroll(int16_t delta);
void band_clear_controls();
uint16_t band_pad_report(uint16_t physical);
uint32_t band_guide_state();
bool band_render_bgra(uint8_t kind, uint32_t width, uint32_t height, uint8_t *bytes,
                      size_t capacity);
}
bool attach_desktop_controls(void *window);
void update_control_guide();
