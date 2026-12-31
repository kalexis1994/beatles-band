#pragma once
#include <cstddef>
#include <cstdint>

// Rust owns bindings, active-device selection, and vector paths.
extern "C" {
struct BandPeripheral {
    uint32_t type, profile;
};
BandPeripheral band_pad_connection(uint32_t port, bool connected, uint32_t device_class);
// Returns true for a bound press so the window can capture mouse releases.
bool band_control_event(uint16_t key, bool pressed);
bool band_setup_active();
bool band_name_editor_open();
void band_setup_character(uint32_t code);
void band_pointer_event(float x, float y, uint32_t event_type);
void band_scroll(float x, float y, int16_t delta);
void band_clear_controls();
using GuestCall = bool (*)(uint32_t entry, uint32_t toc, uint64_t a0, uint64_t a1,
                           uint64_t a2, uint64_t a3, uint64_t *result);
void band_prepare_stage_panel(uint8_t *guest_base, uint32_t directory, GuestCall call);
struct ControllerReport {
    uint16_t buttons;
    uint8_t digital_only, center_left, override_right_x, right_x, override_right_y, right_y;
};
static_assert(sizeof(ControllerReport) == 8);
ControllerReport band_route_pad(uint32_t port, uint16_t buttons, uint8_t left_x, uint8_t left_y,
                                bool fresh, uint8_t *guest_base,
                                GuestCall call);
uint32_t band_active_device();
bool band_vector_shader(uint64_t profile, char *output, size_t capacity);
bool band_scene_highlight_shader(char *output, size_t capacity);
bool band_cursor_bgra(uint32_t width, uint32_t height, uint8_t *bytes, size_t capacity, uint32_t frame);
uint32_t band_cursor_frame();
}
bool attach_desktop_controls(void *window);
void sync_input_pane(void *owner);
void sync_desktop_cursor();
