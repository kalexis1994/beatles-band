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
void band_scroll(int16_t delta);
void band_clear_controls();
using GuestCall = bool (*)(uint32_t entry, uint32_t toc, uint64_t a0, uint64_t a1,
                           uint64_t a2, uint64_t a3, uint64_t *result);
uint16_t band_pad_report(uint16_t physical, uint8_t *guest_base, GuestCall call);
void band_prepare_stage_panel(uint8_t *guest_base, uint32_t directory, GuestCall call);
struct ControllerReport {
    uint16_t buttons, digital_only;
};
ControllerReport band_controller_buttons(uint32_t port, uint16_t buttons, uint8_t *guest_base,
                                         GuestCall call);
uint32_t band_active_device();
bool band_vector_shader(uint32_t profile, char *output, size_t capacity);
bool band_scene_highlight_shader(char *output, size_t capacity);
bool band_cursor_bgra(uint32_t width, uint32_t height, uint8_t *bytes, size_t capacity);
}
bool attach_desktop_controls(void *window);
void sync_input_pane(void *owner);
