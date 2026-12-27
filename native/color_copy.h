#pragma once

typedef struct BandColorCopy {
    u32 source_base, destination_base, tile_bytes, pitch_bytes, offset_bytes;
    u32 width, height, input_size, output_size, clip_size, step_x, step_y;
} BandColorCopy;
_Static_assert(sizeof(BandColorCopy) == 48, "Color copy ABI mismatch");

extern _Bool band_can_copy_color(BandColorCopy copy);
int band_engine_copy_color(BandColorCopy copy);
int band_vk_copy_color(u32 source, u32 destination, BandColorCopy copy);
