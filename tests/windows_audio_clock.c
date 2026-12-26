#include "windows_audio_clock.h"
#include <assert.h>

static void test_paired_device_reads(void) {
    // Simulate a WASAPI device consuming 512 frames at once. With sufficient
    // padding the second block must still wait for the next PS3 deadline.
    audio_pace_state pace;
    audio_pace_init(&pace, 0);
    for (uint64_t i = 0; i < 10000; ++i) {
        const uint64_t now = i * 16000000ULL / 3;
        const uint32_t queued = 3 + (uint32_t)(i % 2);
        assert(audio_pace_decide(&pace, now, queued, true).action == AUDIO_PACE_ACTION_MIX);
        const audio_pace_decision next = audio_pace_decide(&pace, now, queued + 1, true);
        assert(next.action == AUDIO_PACE_ACTION_SLEEP);
        assert(next.deadline_ns == (i + 1) * 16000000ULL / 3);
    }
}

static void test_clock_lifecycle(void) {
    BandAudioClock clock = band_audio_clock_start();
    assert(band_audio_block_due(&clock, 0));
    const uint64_t initial_restarts = clock.pace.reanchor_count;
    // Force a late wakeup. Dropping the backlog must not create a burst.
    clock.origin.QuadPart -= clock.frequency.QuadPart;
    assert(band_audio_block_due(&clock, 3));
    assert(clock.pace.period_idx == 1 && clock.pace.reanchor_count == initial_restarts + 1);
    band_audio_clock_stop(&clock);
}

int main(void) {
    test_paired_device_reads();
    test_clock_lifecycle();
    return 0;
}
