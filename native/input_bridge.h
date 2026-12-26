#pragma once
#include <cstddef>
#include <cstdint>

// Rust owns bindings, active-device selection, and vector paths.
extern "C" {
void band_control_event(uint16_t key, bool pressed);
void band_pointer_event(float x, float y, uint32_t event_type);
void band_scroll(int16_t delta);
void band_clear_controls();
struct BandInputReport {
    uint32_t buttons, entry, toc;
    uint64_t arguments[3];
};
using GuestQuery = uint32_t (*)(uint32_t entry, uint32_t toc, uint32_t receiver);
BandInputReport band_pad_report(uint16_t physical, const uint8_t *guest_base, GuestQuery query);
uint32_t band_active_device();
bool band_vector_shader(uint32_t profile, char *output, size_t capacity);
bool band_scene_highlight_shader(char *output, size_t capacity);
bool band_cursor_bgra(uint32_t width, uint32_t height, uint8_t *bytes, size_t capacity);
}
bool attach_desktop_controls(void *window);
