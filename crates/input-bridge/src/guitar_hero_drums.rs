//! Translate a five-surface Guitar Hero kit into four Rock Band lanes.
//! The two physical green-lane choices remain distinct until the final poll.
mod emulation;
pub(crate) mod receiver;
pub(crate) mod report;
#[cfg(test)]
mod tests;

use crate::{
    drum_surface::{DrumSurface, Targets},
    virtual_drums::Keys,
};
use receiver::Receiver;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Model {
    WorldTour,
    WarriorsOfRock,
    Xbox360,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Contact {
    #[default]
    Snare,
    YellowCymbal,
    BlueTom,
    OrangeCymbal,
    GreenTom,
    Kick,
    HiHatPedal,
}

impl Contact {
    // Left to right across the kit, followed by the two pedal inputs.
    const ALL: [Self; 7] = [
        Self::Snare,
        Self::YellowCymbal,
        Self::BlueTom,
        Self::OrangeCymbal,
        Self::GreenTom,
        Self::Kick,
        Self::HiHatPedal,
    ];

    fn surface(self) -> DrumSurface {
        match self {
            Self::Snare => DrumSurface::RedPad,
            Self::YellowCymbal => DrumSurface::YellowCymbal,
            Self::BlueTom => DrumSurface::BlueTom,
            Self::OrangeCymbal => DrumSurface::GreenCymbal,
            Self::GreenTom => DrumSurface::GreenTom,
            Self::Kick | Self::HiHatPedal => DrumSurface::Kick,
        }
    }

    #[cfg(any(test, all(windows, feature = "song-benchmark")))]
    fn for_chart(surface: DrumSurface) -> Self {
        match surface {
            DrumSurface::RedPad => Self::Snare,
            DrumSurface::YellowTom | DrumSurface::YellowCymbal => Self::YellowCymbal,
            DrumSurface::BlueTom | DrumSurface::BlueCymbal => Self::BlueTom,
            DrumSurface::GreenCymbal => Self::OrangeCymbal,
            DrumSurface::GreenTom => Self::GreenTom,
            DrumSurface::Kick => Self::Kick,
        }
    }
}

pub(crate) struct Kit {
    model: Model,
    keys: Keys,
    receiver: Receiver,
}

impl Kit {
    pub fn parse(value: &str) -> Option<Self> {
        let model = match value {
            "world-tour" => Model::WorldTour,
            "gh5" | "band-hero" | "warriors-of-rock" => Model::WarriorsOfRock,
            "gh-xbox360" => Model::Xbox360,
            _ => return None,
        };
        Some(Self {
            model,
            keys: Keys::default(),
            receiver: Receiver::default(),
        })
    }

    pub fn clear(&mut self) {
        self.keys = Keys::default();
        self.receiver = Receiver::default();
    }

    pub fn key(&mut self, key: u16, down: bool) -> bool {
        let Ok(key) = u8::try_from(key) else {
            return false;
        };
        let Some(index) = b"AWDRF B".iter().position(|k| *k == key) else {
            return false;
        };
        self.keys.update(index, down);
        true
    }

    pub fn poll(&mut self, targets: Targets) -> u16 {
        let mask = self.keys.take();
        let contacts = Contact::ALL
            .into_iter()
            .enumerate()
            .filter_map(|(i, contact)| (mask & (1 << i) != 0).then_some(contact));
        self.submit(contacts, targets)
    }

    #[cfg(any(test, all(windows, feature = "song-benchmark")))]
    pub fn play(&mut self, hits: impl Iterator<Item = DrumSurface>, targets: Targets) -> u16 {
        self.submit(hits.map(Contact::for_chart), targets)
    }

    fn submit(&mut self, hits: impl Iterator<Item = Contact>, targets: Targets) -> u16 {
        let at = Instant::now();
        let packet = emulation::Packet::encode(self.model, hits.map(|hit| (hit, 96)));
        let neutral = emulation::Packet::encode(self.model, std::iter::empty());
        self.receiver
            .ingest(self.model, packet.bytes(), targets, at);
        self.receiver
            .ingest(self.model, neutral.bytes(), targets, at);
        self.receiver.poll(targets)
    }
}
