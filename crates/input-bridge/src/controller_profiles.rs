//! Presentation follows the physical controller, independently of its guest instrument.
use crate::gamepad_bindings::Layout;
use crate::local_lobby::PORT_COUNT;
use input_prompts::{controls::Device, device_icons::DeviceIcon};
use std::collections::BTreeMap;
use std::env;

pub(crate) type SavedLayouts = BTreeMap<String, Layout>;

struct Connected {
    instance: u32,
    key: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Family {
    #[default]
    Xbox,
    DualSense,
}

#[derive(Default, Clone, Copy)]
struct Preference {
    family: Option<Family>,
    midi_icon: bool,
}

impl Preference {
    fn parse(name: Option<&str>, original: bool) -> Self {
        let family = match name {
            Some("xbox") => Some(Family::Xbox),
            Some("dualsense") => Some(Family::DualSense),
            _ => original.then_some(Family::DualSense),
        };
        Self {
            family,
            midi_icon: name == Some("midi"),
        }
    }
}

#[derive(Default)]
pub(crate) struct Profiles {
    detected: [Family; PORT_COUNT],
    preferences: [Preference; PORT_COUNT],
    connected: [Option<Connected>; PORT_COUNT],
    pub saved: SavedLayouts,
}

impl Profiles {
    pub fn instance(&self, port: usize) -> Option<u32> {
        self.connected.get(port)?.as_ref().map(|pad| pad.instance)
    }

    /// A serial distinguishes physical units across ports. When it is
    /// missing or repeated, reserve an ordinal until that unit disconnects.
    pub fn connect(&mut self, port: usize, instance: u32, identity: &str) {
        if self.instance(port) == Some(instance) {
            return;
        }
        self.connected[port] = None;
        let Some(key) = (1..PORT_COUNT)
            .map(|i| format!("{identity}#{i}"))
            .find(|key| self.connected.iter().flatten().all(|pad| pad.key != *key))
        else {
            return;
        };
        self.connected[port] = Some(Connected { instance, key });
    }

    pub fn disconnect(&mut self, port: usize) {
        self.connected[port] = None;
    }

    pub fn layout(&self, port: usize) -> Option<&Layout> {
        self.saved.get(&self.connected.get(port)?.as_ref()?.key)
    }

    pub fn edit(&mut self, port: usize) -> Option<&mut Layout> {
        let key = &self.connected.get(port)?.as_ref()?.key;
        let icons = self.preferences[port].family;
        Some(self.saved.entry(key.clone()).or_insert_with(|| {
            let mut layout = Layout::default();
            layout.icons = icons;
            layout
        }))
    }

    pub fn reset_buttons(&mut self, port: usize) {
        if let Some(layout) = self.edit(port) {
            let icons = layout.icons;
            *layout = Layout::default();
            layout.icons = icons;
        }
    }

    pub fn from_environment() -> Self {
        let original = env::var_os("BAND_ORIGINAL_PAD").is_some();
        Self {
            preferences: std::array::from_fn(|port| {
                Preference::parse(
                    env::var(format!("BAND_PAD_ICON_{port}")).ok().as_deref(),
                    original,
                )
            }),
            ..Self::default()
        }
    }

    pub fn identify(&mut self, port: usize, family: Family) {
        self.detected[port] = family;
    }

    pub(crate) fn detected(&self, port: usize) -> Family {
        self.detected[port]
    }

    pub fn prompts(&self, port: usize) -> Device {
        if port == 0 {
            return Device::Keyboard;
        }
        match self.preference(port).unwrap_or(self.detected[port]) {
            Family::Xbox => Device::Xbox,
            Family::DualSense => Device::DualSense,
        }
    }

    pub(crate) fn preference(&self, port: usize) -> Option<Family> {
        self.layout(port)
            .map_or(self.preferences[port].family, |layout| layout.icons)
    }
    pub(crate) fn port_default(&self, port: usize) -> Option<Family> {
        self.preferences[port].family
    }
    pub(crate) fn restore_preferences(&mut self) {
        self.saved.clear();
        self.preferences = Self::from_environment().preferences;
    }
    pub(crate) fn set_preference(&mut self, port: usize, family: Option<Family>) {
        self.preferences[port].family = family;
    }

    pub(crate) fn cycle_prompts(&mut self, port: usize) {
        let next = match self.preference(port) {
            None => Some(Family::Xbox),
            Some(Family::Xbox) => Some(Family::DualSense),
            Some(Family::DualSense) => None,
        };
        if let Some(layout) = self.edit(port) {
            layout.icons = next;
        } else {
            self.preferences[port].family = next;
        }
    }

    pub fn icon(&self, port: usize) -> DeviceIcon {
        match self.prompts(port) {
            Device::Keyboard | Device::Mouse => DeviceIcon::Keyboard,
            _ if self.preferences[port].midi_icon => DeviceIcon::Midi,
            Device::Xbox => DeviceIcon::Xbox,
            Device::DualSense => DeviceIcon::DualSense,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_override_cannot_change_the_desktop_or_another_port() {
        let mut profiles = Profiles::default();
        profiles.preferences[0] = Preference::parse(Some("xbox"), false);
        profiles.preferences[1] = Preference::parse(Some("xbox"), true);
        profiles.preferences[3] = Preference::parse(Some("midi"), false);
        for port in 1..PORT_COUNT {
            profiles.identify(port, Family::DualSense);
        }
        assert_eq!(
            [0, 1, 2, 3].map(|port| profiles.icon(port)),
            [
                DeviceIcon::Keyboard,
                DeviceIcon::Xbox,
                DeviceIcon::DualSense,
                DeviceIcon::Midi
            ]
        );
        assert_eq!(
            [0, 1, 2, 3].map(|port| profiles.prompts(port)),
            [
                Device::Keyboard,
                Device::Xbox,
                Device::DualSense,
                Device::DualSense
            ]
        );
    }

    #[test]
    fn port_preferences_take_priority_and_midi_is_only_a_marker() {
        assert_eq!(Preference::parse(None, false).family, None);
        assert_eq!(
            Preference::parse(Some("dualsense"), false).family,
            Some(Family::DualSense)
        );
        assert_eq!(
            Preference::parse(Some("xbox"), true).family,
            Some(Family::Xbox)
        );
        let midi = Preference::parse(Some("midi"), false);
        assert!(midi.midi_icon);
        assert_eq!(midi.family, None);
    }
}
