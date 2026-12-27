#pragma once
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef struct PanelBounds {
    uint32_t left, top, width, height;
} PanelBounds;
PanelBounds band_selector_bounds(void);
float band_selector_rgba(uint8_t *destination, uint32_t capacity, uint32_t width, uint32_t height);
#ifdef __cplusplus
}
#endif
