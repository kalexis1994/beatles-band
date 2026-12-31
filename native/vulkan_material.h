#pragma once

// The batch owns the handles. Rust only selects a slot in this recording.
typedef struct {
    uint64_t views[16], samplers[16], buffer;
    uint32_t vertex_bytes, pixel_bytes, cube_mask, active_mask;
} BandVkMaterial;

typedef struct {
    BandVkMaterial material;
    uint64_t recording, descriptor;
} BandVkMaterialEntry;

_Static_assert(sizeof(BandVkMaterial) == 280 && sizeof(BandVkMaterialEntry) == 296 &&
               offsetof(BandVkMaterialEntry, descriptor) == 288, "Review the Rust material ABI");
extern uint64_t *band_vk_material_slot(BandVkMaterialEntry cache[128],
                                       const BandVkMaterial *material, uint64_t recording);
