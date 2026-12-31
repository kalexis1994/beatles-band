#include <assert.h>
#include <stdint.h>

typedef uint8_t u8;
typedef uint32_t u32;
typedef struct { u32 calls, end; } rsx_state;

static u8 vm_base[64];
static u32 mapped_address, mappings, reads, transforms, commands, methods[8];
static int accept;

static u32 gcm_io2ea(u32 offset) {
    assert(offset == 4);
    ++mappings;
    return mapped_address;
}

static u32 vm_read32(u32 address) {
    assert(address == mapped_address + reads * 4);
    return ++reads;
}

static void rsx_draw_engine_method(u32 method, u32 value) {
    assert(value == commands + 1);
    methods[commands++] = method;
}

static void gcm_3d_method(rsx_state *state, u32 method, u32 value, int live, u32 end) {
    assert(!live && commands == state->calls + 1);
    assert(methods[state->calls] == method && value == commands);
    ++state->calls;
    state->end = end;
}

#include "gcm_draw_packets.h"

int band_engine_transform(u32 method, const u8 *source, u32 count) {
    assert(source == vm_base + mapped_address && count == 4 && method == 0xb80);
    ++transforms;
    return accept;
}

int main(void) {
    rsx_state state = {0};
    assert(!band_draw_packet(&state, 0xffff8, 0xb80, 4, 0));
    assert(!band_draw_packet(&state, 0xfffffffc, 0xb80, 1, 0));
    assert(!band_draw_packet(&state, 0, 0xb80, 0, 0));
    assert(!band_draw_packet(&state, 0, 0xb80, 2048, 0));
    assert(!mappings);
    assert(!band_draw_packet(&state, 0, 0xb80, 4, 0));
    mapped_address = 3;
    assert(!band_draw_packet(&state, 0, 0xb80, 4, 0));

    mapped_address = 4;
    accept = 1;
    assert(band_draw_packet(&state, 0, 0xb80, 4, 0));
    assert(mappings == 3 && transforms == 1 && !reads && !commands && !state.calls);
    accept = 0;
    assert(band_draw_packet(&state, 0, 0xb80, 4, 0));
    assert(mappings == 4 && transforms == 2 && reads == 4 && state.end == 20);
    for (u32 i = 0; i < 4; ++i) assert(methods[i] == 0xb80 + 4 * i);

    // Non-incrementing words must all reach the same method, in order.
    reads = commands = state.calls = 0;
    assert(band_draw_packet(&state, 0, 0x1f00, 3, 2));
    assert(mappings == 5 && transforms == 2 && state.calls == 3 && state.end == 16);
    for (u32 i = 0; i < 3; ++i) assert(methods[i] == 0x1f00);
    return 0;
}
