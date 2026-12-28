// Mock the queue and command list without a device or game.
#include <assert.h>
#include <stdint.h>
#include <stdio.h>

typedef uint64_t u64;
typedef int HRESULT;
#define FAILED(status) ((status) < 0)
typedef enum { LD_FLUSH_PRESENT, LD_FLUSH_GUEST_REFERENCE, LD_FLUSH_MOVIE } ld_flush_reason;

enum {
    VERT_BUFFER_SIZE = 1024, INDEX_BUFFER_SIZE = 512, CB_RING_BYTES = 256,
    PS_CB_RING_BYTES = 128, SRV_RING_TABLES = 8, SMP_RING_TABLES = 4,
    UPLOAD_SIZE = 1024, MAX_RETIRED_TEXTURES = 32
};
struct MockDevice;
struct Methods {
    u64 (*GetCompletedValue)(struct MockDevice *);
    HRESULT (*Reset)(struct MockDevice *, void *, void *);
};
struct MockDevice { const struct Methods *lpVtbl; };

static struct {
    u64 pending_present;
    int ready, scene_present_result;
    unsigned retained_frames, vb_used, ib_used, cb_used, ps_cb_used, srv_ring_used;
    unsigned smp_ring_used, upload_used, n_retired_textures, draws_since_flush;
    _Bool sample_pending;
    struct MockDevice *fence, *list;
    void *alloc, *bound_scene_pipeline;
} g;
static _Bool g_ld_debug_layer_enabled, enabled = 1;
static u64 completed, retired, waited;
static _Bool fail_wait;
static unsigned resets;
static HRESULT reset_result;
static void ld_dump_dred(const char *operation, HRESULT result) {
    assert(operation && FAILED(result));
}
#include "frame_retirement.h"

_Bool band_overlap_present(void) { return enabled; }
static u64 completion(struct MockDevice *device) {
    assert(device == g.fence);
    return completed;
}
static HRESULT reset(struct MockDevice *device, void *allocator, void *pipeline) {
    assert(device == g.list && allocator == g.alloc && !pipeline);
    ++resets;
    return reset_result;
}

static void band_wait_for_submission(ld_flush_reason reason, u64 value) {
    assert(reason == LD_FLUSH_PRESENT && value == g.pending_present);
    assert(value > completed && value > retired);
    waited = value;
    if (fail_wait) g.ready = 0;
    else completed = value;
}

static void band_retire_commands(ld_flush_reason reason, u64 value) {
    (void)reason;
    assert(value > retired && value >= g.pending_present);
    retired = completed = value;
}

int main(void) {
    const struct Methods methods = {completion, reset};
    struct MockDevice device = {&methods};
    g.ready = 1;
    g.fence = g.list = &device;
    g.bound_scene_pipeline = g.alloc = &device;
    g.draws_since_flush = 4;
    g.vb_used = 24;
    g.n_retired_textures = 2;
    band_finish_submission(LD_FLUSH_PRESENT, 1);
    assert(g.pending_present == 1 && retired == 0 && resets == 1);
    assert(!g.bound_scene_pipeline && !g.draws_since_flush);
    assert(g.vb_used == 24 && g.n_retired_textures == 2);

    // Wait only for the oldest submission and keep all upload ranges live.
    band_finish_submission(LD_FLUSH_PRESENT, 2);
    assert(waited == 1 && retired == 0 && g.pending_present == 2);
    assert(resets == 2 && g.retained_frames == 2);
    assert(g.vb_used == 24 && g.n_retired_textures == 2);
    band_finish_submission(LD_FLUSH_PRESENT, 3);
    assert(waited == 2 && retired == 0 && g.pending_present == 3);

    // Once the queue catches up the latest allocator can be recycled for free.
    completed = 4;
    band_finish_submission(LD_FLUSH_PRESENT, 4);
    assert(retired == 4 && !g.pending_present && !g.retained_frames && waited == 2);
    // Start a fresh sequence for the bounded retention test.
    completed = retired = waited = 2;
    for (u64 fence = 3; fence < 10; ++fence) {
        completed = fence - 1;
        band_finish_submission(LD_FLUSH_PRESENT, fence);
        assert(g.pending_present == fence && retired == 2);
    }
    completed = 9;
    band_finish_submission(LD_FLUSH_PRESENT, 10);
    assert(retired == 10 && !g.retained_frames);

    g.cb_used = CB_RING_BYTES / 2;
    band_finish_submission(LD_FLUSH_PRESENT, 11);
    assert(retired == 11);
    g.cb_used = 0;
    band_finish_submission(LD_FLUSH_PRESENT, 12);
    assert(g.pending_present == 12);
    band_finish_submission(LD_FLUSH_GUEST_REFERENCE, 13);
    assert(retired == 13 && !g.pending_present);
    band_finish_submission(LD_FLUSH_MOVIE, 14);
    assert(retired == 14);

    g.sample_pending = 1;
    band_finish_submission(LD_FLUSH_PRESENT, 15);
    assert(retired == 15);
    g.sample_pending = 0;
    g_ld_debug_layer_enabled = 1;
    band_finish_submission(LD_FLUSH_PRESENT, 16);
    assert(retired == 16);
    g_ld_debug_layer_enabled = 0;
    enabled = 0;
    band_finish_submission(LD_FLUSH_PRESENT, 17);
    assert(retired == 17);
    enabled = 1;
    completed = 18;
    band_finish_submission(LD_FLUSH_PRESENT, 18);
    assert(retired == 18);

    band_finish_submission(LD_FLUSH_PRESENT, 19);
    const unsigned before = resets;
    fail_wait = 1;
    band_finish_submission(LD_FLUSH_PRESENT, 20);
    assert(!g.ready && waited == 19 && retired == 18 && resets == before);
    assert(g.pending_present == 19 && g.retained_frames == 1);

    g.ready = 1;
    fail_wait = 0;
    g.pending_present = 0;
    g.retained_frames = 0;
    reset_result = -1;
    band_finish_submission(LD_FLUSH_PRESENT, 19);
    assert(!g.ready && !g.pending_present && retired == 18);
    return 0;
}
