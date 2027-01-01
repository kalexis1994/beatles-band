//! One opt-in desktop kit. Only drum gameplay takes over its mapped keys.
use crate::{drum_surface::Targets, guitar_hero_drums, rock_band_drums};
use std::collections::VecDeque;

pub(crate) enum Kit {
    RockBand(rock_band_drums::Kit),
    GuitarHero(guitar_hero_drums::Kit),
}

impl Kit {
    pub fn parse(value: &str) -> Option<Self> {
        if let Some(kit) = rock_band_drums::Kit::parse(value) {
            return Some(Self::RockBand(kit));
        }
        guitar_hero_drums::Kit::parse(value).map(Self::GuitarHero)
    }

    #[cfg(windows)]
    pub fn from_environment() -> Option<Self> {
        let value = std::env::var("BAND_VIRTUAL_DRUMS").ok()?;
        let Some(kit) = Self::parse(value.trim()) else {
            eprintln!("[drums] Unknown BAND_VIRTUAL_DRUMS profile. See docs/controls.md");
            return None;
        };
        eprintln!("[drums] Emulating {} on desktop port 0", value.trim());
        Some(kit)
    }

    /// Only independently playable tom/cymbal pairs require chart markers.
    pub fn paired_lanes(&self) -> [bool; 3] {
        match self {
            Self::RockBand(kit) => [kit.pro(); 3],
            Self::GuitarHero(_) => [false, false, true],
        }
    }

    pub fn clear(&mut self) {
        match self {
            Self::RockBand(kit) => kit.clear(),
            Self::GuitarHero(kit) => kit.clear(),
        }
    }

    pub fn key(&mut self, key: u16, down: bool) -> bool {
        match self {
            Self::RockBand(kit) => kit.key(key, down),
            Self::GuitarHero(kit) => kit.key(key, down),
        }
    }

    pub fn poll(&mut self, targets: Targets) -> u16 {
        match self {
            Self::RockBand(kit) => kit.poll(targets),
            Self::GuitarHero(kit) => kit.poll(targets),
        }
    }

    #[cfg(all(windows, feature = "song-benchmark"))]
    pub fn play(
        &mut self,
        hits: impl Iterator<Item = crate::drum_surface::DrumSurface>,
        targets: Targets,
    ) -> u16 {
        match self {
            Self::RockBand(kit) => kit.play(hits, targets),
            Self::GuitarHero(kit) => kit.play(hits, targets),
        }
    }
}

/// Bundle short taps between polls. Repeating one key starts a new chord.
#[derive(Default)]
pub(super) struct Keys {
    held: u16,
    pending: VecDeque<u16>,
}

impl Keys {
    pub fn update(&mut self, index: usize, down: bool) {
        let bit = 1u16 << index;
        if !down {
            self.held &= !bit;
            return;
        }
        if self.held & bit != 0 {
            return;
        }
        self.held |= bit;
        if let Some(last) = self.pending.back_mut()
            && *last & bit == 0
        {
            *last |= bit;
            return;
        }
        if self.pending.len() == 32 {
            self.pending.pop_front();
        }
        self.pending.push_back(bit);
    }

    pub fn take(&mut self) -> u16 {
        self.pending.pop_front().unwrap_or_default()
    }
}
