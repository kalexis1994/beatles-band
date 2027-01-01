//! Opt-in desktop drum receiver for Windows. No system HID devices are
//! installed and the normal keyboard keeps ownership outside drum gameplay.
mod emulation;
mod receiver;
mod report;
#[cfg(test)]
mod tests;

use crate::drum_surface::{DrumSurface, Targets};
use emulation::Contacts;
use receiver::Receiver;
use std::{collections::VecDeque, time::Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Model {
    Rb1,
    Rb2,
    Pro,
}

impl Model {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "rb1" => Some(Self::Rb1),
            "rb2" => Some(Self::Rb2),
            "pro" => Some(Self::Pro),
            _ => None,
        }
    }
}

pub(crate) struct Kit {
    model: Model,
    held: u16,
    pending: VecDeque<(u16, Contacts)>,
    receiver: Receiver,
}

impl Kit {
    fn new(model: Model) -> Self {
        Self {
            model,
            held: 0,
            pending: VecDeque::new(),
            receiver: Receiver::default(),
        }
    }

    #[cfg(windows)]
    pub fn from_environment() -> Option<Self> {
        let value = std::env::var("BAND_VIRTUAL_DRUMS").ok()?;
        let Some(model) = Model::parse(value.trim()) else {
            eprintln!("[drums] Expected BAND_VIRTUAL_DRUMS=rb1, rb2 or pro");
            return None;
        };
        eprintln!("[drums] Emulating a Rock Band {model:?} receiver on desktop port 0");
        Some(Self::new(model))
    }

    pub fn pro(&self) -> bool {
        self.model == Model::Pro
    }

    pub fn clear(&mut self) {
        self.held = 0;
        self.pending.clear();
        self.receiver = Receiver::default();
    }

    /// Group keys pressed between reads, preserving short taps and repeats.
    pub fn key(&mut self, key: u16, down: bool) -> bool {
        let Ok(key) = u8::try_from(key) else {
            return false;
        };
        let Some(index) = b"ASDF WERB".iter().position(|k| *k == key) else {
            return false;
        };
        if (5..=7).contains(&index) && !self.pro() || index == 8 && self.model == Model::Rb1 {
            return false;
        }
        let bit = 1 << index;
        if !down {
            self.held &= !bit;
            return true;
        }
        if self.held & bit != 0 {
            return true;
        }
        self.held |= bit;
        if self.pending.back().is_none_or(|(keys, _)| keys & bit != 0) {
            if self.pending.len() == 32 {
                self.pending.pop_front();
            }
            self.pending.push_back((0, Contacts::default()));
        }
        if let Some((keys, contacts)) = self.pending.back_mut() {
            *keys |= bit;
            if let Some(&hit) = DrumSurface::ALL.get(index) {
                contacts.hit(hit, 192);
            } else {
                contacts.pedals |= 2;
            }
        }
        true
    }

    pub fn poll(&mut self, targets: Targets) -> u16 {
        let (_, contacts) = self.pending.pop_front().unwrap_or_default();
        self.submit(contacts, targets)
    }

    #[cfg(all(windows, feature = "song-benchmark"))]
    pub fn play(&mut self, hits: impl Iterator<Item = DrumSurface>, targets: Targets) -> u16 {
        let mut contacts = Contacts::default();
        for surface in hits {
            contacts.hit(surface, 192);
        }
        self.submit(contacts, targets)
    }

    fn submit(&mut self, contacts: Contacts, targets: Targets) -> u16 {
        let at = Instant::now();
        let packet = contacts.packet(self.model);
        let neutral = Contacts::default().packet(self.model);
        let buttons = self
            .receiver
            .ingest(self.model, &packet, targets, at)
            .unwrap_or(0);
        self.receiver.ingest(self.model, &neutral, targets, at);
        buttons | self.receiver.poll(targets)
    }
}
