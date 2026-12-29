// Exercise the renderer adapter with synthetic resource identities.
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef uint32_t u32;
typedef uint64_t u64;
typedef unsigned ID3D12Resource;
enum { MAX_SURFACES = 64, LD_SWIN_PER = 2 };
#define PS3_LOG_FIRST(counter, limit) (0)
typedef struct { int valid, resolve_src; u32 location, offset; } display_buffer_t;
typedef struct {
    ID3D12Resource *tex, *fb_tex;
    struct { ID3D12Resource *tex; } swin[LD_SWIN_PER];
    u32 location, offset;
} surface_t;
typedef struct { ID3D12Resource *tex, *snapshot; int valid; } zdepth_t;
static struct {
    display_buffer_t display_buffers[8];
    surface_t surfaces[MAX_SURFACES];
    zdepth_t zdepths[MAX_SURFACES];
    ID3D12Resource *light[MAX_SURFACES];
    u32 light_valid[MAX_SURFACES], color_used[MAX_SURFACES], depth_used[MAX_SURFACES];
    u32 n_surfaces, retained_frames;
} g;
static u32 g_ld_frames = 41;
static unsigned retired;
static void retire_texture(ID3D12Resource *texture) {
    assert(*texture < 7 && !(retired & (1u << *texture)));
    retired |= 1u << *texture;
}
#include "surface_lifetime.h"

u32 band_idle_target(const u32 (*used)[MAX_SURFACES], u64 pinned, u32 frame, u32 retained) {
    assert(used == &g.color_used && frame == 41 && retained == 3);
    assert(pinned == ((u64)1 << 63 | 1u << 5));
    return 4;
}

int main(void) {
    unsigned resources[] = {0, 1, 2, 3, 4, 5, 6, 7, 8};
    assert(band_color_slot() == 0);
    g.n_surfaces = MAX_SURFACES;
    g.retained_frames = 3;
    g.display_buffers[7] = (display_buffer_t){1, 64, 1, 72};
    g.surfaces[5].location = 1;
    g.surfaces[5].offset = 72;
    assert(band_color_slot() == 4);
    surface_t *s = &g.surfaces[4];
    *s = (surface_t){resources, resources + 1, {{resources + 2}, {resources + 3}}, 1, 80};
    g.light[4] = resources + 4;
    g.light_valid[4] = 1;
    band_replace_color(4, resources + 7);
    assert(retired == 31 && s->tex == resources + 7 && g.color_used[4] == 41);
    assert(!s->fb_tex && !s->swin[0].tex && !s->swin[1].tex && !s->offset);
    assert(!g.light[4] && !g.light_valid[4]);
    zdepth_t *z = &g.zdepths[4];
    *z = (zdepth_t){resources + 5, resources + 6, 1};
    band_replace_depth(4, resources + 8);
    assert(retired == 127 && z->tex == resources + 8 && g.depth_used[4] == 41);
    assert(!z->snapshot && !z->valid && s->tex == resources + 7);
    return 0;
}
