//! Opt-in desktop drum receiver for Windows. No system HID devices are
//! installed and the normal keyboard keeps ownership outside drum gameplay.
mod emulation;
pub(crate) mod receiver;
pub(crate) mod report;
#[cfg(test)]
mod tests;

use crate::drum_surface::{DrumSurface, Targets};
use crate::virtual_drums::Keys;
use emulation::Contacts;
use receiver::Receiver;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Model {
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
    keys: Keys,
    receiver: Receiver,
}

impl Kit {
    fn new(model: Model) -> Self {
        Self {
            model,
            keys: Keys::default(),
            receiver: Receiver::default(),
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Model::parse(value).map(Self::new)
    }

    pub fn pro(&self) -> bool {
        self.model == Model::Pro
    }

    pub fn clear(&mut self) {
        self.keys = Keys::default();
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
        self.keys.update(index, down);
        true
    }

    pub fn poll(&mut self, targets: Targets) -> u16 {
        let keys = self.keys.take();
        let mut contacts = Contacts::default();
        for (index, surface) in DrumSurface::ALL.into_iter().enumerate() {
            if keys & (1 << index) != 0 {
                contacts.hit(surface, 192);
            }
        }
        if keys & (1 << 8) != 0 {
            contacts.pedals |= 2;
        }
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
