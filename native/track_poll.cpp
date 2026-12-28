#include "ppu_stage_abi.h"

extern "C" void band_note_poll_time(double song_ms);

// BLES00532 TrackWatcherImpl::Poll receives the song position in f1.
// Leave the original call and all guest registers unchanged.
void band_observe_track_poll(ppu_context *context);
void band_observe_track_poll(ppu_context *context) {
    band_note_poll_time(context->fpr[1]);
    func_002D6568(context);
}
