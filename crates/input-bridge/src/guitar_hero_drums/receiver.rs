//! Preserve physical contacts until the Rock Band lane assignment is known.
use super::{Contact, Model, report::Frame};
use crate::drum_surface::{
    DrumSurface, Targets,
    strikes::{Strike, Strikes},
};
use std::time::Instant;

#[derive(Default)]
pub(crate) struct Receiver {
    previous: Frame,
    queue: Strikes<Contact>,
}

impl Receiver {
    pub fn ingest(&mut self, model: Model, bytes: &[u8], targets: Targets, at: Instant) -> bool {
        let Some(frame) = model.decode(bytes) else {
            return false;
        };
        self.ingest_frame(frame, targets, at);
        true
    }

    pub(crate) fn ingest_frame(&mut self, frame: Frame, targets: Targets, at: Instant) {
        let mut green_sent = false;
        for (index, source) in Contact::ALL.into_iter().enumerate() {
            let velocity = frame.velocities[index];
            if velocity == 0 || self.previous.velocities[index] != 0 {
                continue;
            }
            let surface = source.surface();
            if matches!(surface, DrumSurface::GreenCymbal | DrumSurface::GreenTom) {
                // Orange and green pressed together must not leave a delayed
                // second green hit. Select only the required physical surface.
                if green_sent || !targets.accepts(surface) {
                    continue;
                }
                green_sent = true;
            }
            self.queue.push(Strike {
                surface,
                source,
                velocity,
                at,
            });
        }
        self.previous = frame;
    }

    pub(crate) fn sync_menu(&mut self, latest: Option<Frame>) {
        self.queue = Default::default();
        if let Some(frame) = latest {
            self.previous = frame;
        }
    }

    pub fn poll(&mut self, targets: Targets) -> u16 {
        self.queue.poll(0, targets, |hit| {
            #[cfg(feature = "song-benchmark")]
            crate::benchmark::report(format!(
                "drum-strike surface={:?} contact={:?} velocity={} age_us={}",
                hit.surface,
                hit.source,
                hit.velocity,
                hit.at.elapsed().as_micros()
            ));
            #[cfg(not(feature = "song-benchmark"))]
            let _ = hit;
        })
    }
}
