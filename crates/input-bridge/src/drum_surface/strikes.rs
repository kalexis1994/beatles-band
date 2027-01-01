//! Each source submits distinct contacts, independent of the wire protocol.
//! Project to classic lanes only when the guest requests a fresh report.
use crate::drum_surface::{DrumSurface, Targets};
use std::{collections::VecDeque, time::Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Strike<Source> {
    pub surface: DrumSurface,
    pub source: Source,
    pub velocity: u8,
    pub at: Instant,
}

#[derive(Default)]
pub(crate) struct Strikes<Source> {
    waiting: VecDeque<Strike<Source>>,
    previous: u16,
}

impl<Source: Copy + Eq> Strikes<Source> {
    pub fn push(&mut self, strike: Strike<Source>) {
        // Bound latency after a burst or a temporarily stalled pad thread.
        if self.waiting.len() == 32 {
            self.waiting.pop_front();
        }
        self.waiting.push_back(strike);
    }

    pub fn silence(&mut self, source: Source) {
        self.waiting.retain(|strike| strike.source != source);
    }

    pub fn poll(
        &mut self,
        other_buttons: u16,
        targets: Targets,
        mut emit: impl FnMut(Strike<Source>),
    ) -> u16 {
        let mut buttons = other_buttons;
        self.waiting.retain(|strike| {
            let bit = strike.surface.button() as u16;
            // A held alternate switch already drives this lane. Never replay
            // a backlog of notes when the musician finally lets it go.
            if other_buttons & bit != 0 {
                emit(*strike);
                return false;
            }
            if (buttons | self.previous) & bit != 0 {
                return true;
            }
            // Only forwarded hits need a release. A rejected tom must not
            // delay a correct cymbal strike in the same report.
            if targets.accepts(strike.surface) {
                buttons |= bit;
            }
            emit(*strike);
            false
        });
        self.previous = buttons;
        buttons
    }
}
