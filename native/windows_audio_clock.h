#pragma once
#include <Windows.h>
#include "audio_pace.h"

// The host can request several blocks per WASAPI event. Advance the guest's
// read cursor at the PS3 cadence, with the device queue as a drift guard.
typedef struct {
    audio_pace_state pace;
    LARGE_INTEGER frequency;
    LARGE_INTEGER origin;
    HANDLE timer;
} BandAudioClock;

static BandAudioClock band_audio_clock_start(void) {
    BandAudioClock clock = {0};
    QueryPerformanceFrequency(&clock.frequency);
    QueryPerformanceCounter(&clock.origin);
    audio_pace_init(&clock.pace, 0);
    clock.timer = CreateWaitableTimerExW(NULL, NULL, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                                         TIMER_MODIFY_STATE | SYNCHRONIZE);
    return clock;
}

static void band_audio_clock_stop(BandAudioClock *clock) {
    if (clock->timer)
        CloseHandle(clock->timer);
}

static uint64_t band_audio_elapsed_ns(const BandAudioClock *clock) {
    LARGE_INTEGER now;
    uint64_t ticks;
    const uint64_t hz = (uint64_t)clock->frequency.QuadPart;
    QueryPerformanceCounter(&now);
    ticks = (uint64_t)(now.QuadPart - clock->origin.QuadPart);
    return (ticks / hz) * 1000000000ULL + (ticks % hz) * 1000000000ULL / hz;
}

static bool band_audio_block_due(BandAudioClock *clock, uint32_t queued_blocks) {
    const audio_pace_decision decision =
        audio_pace_decide(&clock->pace, band_audio_elapsed_ns(clock), queued_blocks, true);
    if (decision.action == AUDIO_PACE_ACTION_MIX)
        return true;
    if (decision.action == AUDIO_PACE_ACTION_SLEEP) {
        LARGE_INTEGER due;
        due.QuadPart = -(LONGLONG)((decision.sleep_ns + 99) / 100);
        if (clock->timer && SetWaitableTimer(clock->timer, &due, 0, NULL, NULL, FALSE))
            WaitForSingleObject(clock->timer, 10);
        else
            Sleep((DWORD)((decision.sleep_ns + 999999) / 1000000));
    }
    // Refresh the device padding after a wait or skipped period.
    return false;
}
