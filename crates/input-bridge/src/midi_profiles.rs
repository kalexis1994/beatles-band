//! Each input has independent settings for a single instrument and a split setup.
//! Channel numbers in the UI are one-based. The array follows the MIDI status nibble.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) type Profiles = BTreeMap<String, Profile>;
pub(crate) const CHANNEL_COUNT: usize = 16;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Assignment {
    #[default]
    Off,
    Guitar,
    Bass,
    Drums,
}

impl Assignment {
    pub fn cycle(&mut self, forward: bool) {
        use Assignment::*;
        *self = match (*self, forward) {
            (Off, true) | (Bass, false) => Guitar,
            (Guitar, true) | (Drums, false) => Bass,
            (Bass, true) | (Off, false) => Drums,
            (Drums, true) | (Guitar, false) => Off,
        };
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(from = "StoredProfile")]
pub(crate) struct Profile {
    pub per_channel: bool,
    pub all: Assignment,
    pub channels: [Assignment; CHANNEL_COUNT],
    pub bindings: crate::midi_bindings::Bindings,
}

#[derive(Deserialize)]
struct StoredProfile {
    per_channel: bool,
    all: Assignment,
    channels: [Assignment; CHANNEL_COUNT],
    #[serde(flatten)]
    mapping: crate::midi_bindings::StoredBindings,
}

impl From<StoredProfile> for Profile {
    fn from(stored: StoredProfile) -> Self {
        Self {
            per_channel: stored.per_channel,
            all: stored.all,
            channels: stored.channels,
            bindings: stored.mapping.into(),
        }
    }
}

impl Profile {
    pub fn route(&self, channel: u8) -> Assignment {
        if self.per_channel {
            self.channels
                .get(channel as usize)
                .copied()
                .unwrap_or_default()
        } else {
            self.all
        }
    }

    pub fn preferred_role(&self) -> Option<band_lobby::PerformanceRole> {
        use band_lobby::PerformanceRole;
        (0..16).find_map(|channel| match self.route(channel) {
            Assignment::Off => None,
            Assignment::Guitar => Some(PerformanceRole::Guitar),
            Assignment::Bass => Some(PerformanceRole::Bass),
            Assignment::Drums => Some(PerformanceRole::Drums),
        })
    }

    pub fn supports(&self, role: band_lobby::PerformanceRole) -> bool {
        use band_lobby::PerformanceRole::*;
        (0..16).any(|channel| {
            matches!(
                (self.route(channel), role),
                (Assignment::Guitar, Guitar)
                    | (Assignment::Bass, Bass)
                    | (Assignment::Drums, Drums)
            )
        })
    }
    /// Reject stale actions when switching mode changes the available rows.
    pub fn change(&mut self, channel: Option<usize>, forward: bool) -> bool {
        let assignment = match (self.per_channel, channel) {
            (false, None) => &mut self.all,
            (true, Some(index)) if index < CHANNEL_COUNT => &mut self.channels[index],
            _ => return false,
        };
        assignment.cycle(forward);
        true
    }
}
