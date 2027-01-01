//! One decoder state per device. Repeated snapshots do not retrigger hits.
use super::{
    Model,
    report::{COLORS, Frame},
};
use crate::drum_surface::{
    DrumSurface, Targets,
    strikes::{Strike, Strikes},
};
use std::time::Instant;

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Contact {
    #[default]
    Pad,
    Cymbal,
    PrimaryPedal,
    SecondaryPedal,
}

#[derive(Default)]
pub(crate) struct Receiver {
    previous: Frame,
    queue: Strikes<Contact>,
}

impl Receiver {
    pub fn ingest(
        &mut self,
        model: Model,
        bytes: &[u8],
        targets: Targets,
        at: Instant,
    ) -> Option<u16> {
        let frame = model.decode(bytes)?;
        let navigation = frame.navigation;
        self.ingest_frame(frame, targets, at);
        Some(navigation)
    }

    pub(crate) fn ingest_frame(&mut self, frame: Frame, targets: Targets, at: Instant) {
        let previous = std::mem::replace(&mut self.previous, frame);
        let frame = &self.previous;
        let mut enqueue = |surface, source, velocity: Option<u8>| {
            self.queue.push(Strike {
                surface,
                source,
                velocity: velocity.unwrap_or(255),
                at,
            });
        };
        for (lane, color) in COLORS.into_iter().enumerate() {
            let pad = frame.pads & !previous.pads & color != 0;
            let cymbal = frame.cymbals & !previous.cymbals & color != 0;
            let surface = DrumSurface::ALL[lane];
            // Two simultaneous contacts of the same color share one guest
            // button. Never turn the second contact into a later extra hit.
            if pad && (!cymbal || targets.accepts(surface)) {
                enqueue(surface, Contact::Pad, frame.pad_velocity[lane]);
            } else if cymbal && lane > 0 {
                enqueue(
                    DrumSurface::PAIRED[lane - 1][1],
                    Contact::Cymbal,
                    frame.cymbal_velocity[lane - 1],
                );
            }
        }
        match frame.pedals & !previous.pedals {
            0 => (),
            2 => enqueue(DrumSurface::Kick, Contact::SecondaryPedal, None),
            _ => enqueue(DrumSurface::Kick, Contact::PrimaryPedal, None),
        }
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
