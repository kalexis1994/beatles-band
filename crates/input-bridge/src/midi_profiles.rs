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
pub(crate) struct Profile {
    pub per_channel: bool,
    pub all: Assignment,
    pub channels: [Assignment; CHANNEL_COUNT],
    #[serde(default)]
    pub bindings: crate::midi_bindings::Bindings,
}

impl Profile {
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
