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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Family {
    #[default]
    Xbox,
    DualSense,
}

#[cfg(any(target_os = "linux", test))]
impl Family {
    // SDL2 controller types, checked against the SDK headers at build time.
    pub(crate) fn from_sdl2(kind: u32, vendor: u16) -> Self {
        match kind {
            3 | 4 | 7 => Self::DualSense,
            0 if vendor == 0x054c => Self::DualSense,
            _ => Self::Xbox,
        }
    }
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
    pub(crate) drums: [Option<[bool; 3]>; PORT_COUNT],
    pub(crate) guitars: [Option<input_prompts::guitar::Style>; PORT_COUNT],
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
        // The same SDL instance can change from gamepad to five-fret guitar
        // when the player saves a profile. Keep each layout under its own key.
        if self.connected[port].as_ref().is_some_and(|pad| {
            pad.instance == instance
                && pad
                    .key
                    .rsplit_once('#')
                    .is_some_and(|(device, _)| device == identity)
        }) {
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
        self.guitars[port] = None;
        self.drums[port] = None;
    }

    pub fn layout(&self, port: usize) -> Option<&Layout> {
        self.saved.get(&self.connected.get(port)?.as_ref()?.key)
    }

    pub fn edit(&mut self, port: usize) -> Option<&mut Layout> {
        let key = &self.connected.get(port)?.as_ref()?.key;
        Some(self.saved.entry(key.clone()).or_default())
    }

    pub fn reset_buttons(&mut self, port: usize) {
        if let Some(layout) = self.edit(port) {
            *layout = Layout::default();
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
        self.preferences[port].family.unwrap_or(self.detected[port])
    }

    pub fn prompts(&self, port: usize) -> Device {
        if port == 0 {
            return Device::Keyboard;
        }
        match self.detected(port) {
            Family::Xbox => Device::Xbox,
            Family::DualSense => Device::DualSense,
        }
    }

    pub fn icon(&self, port: usize) -> DeviceIcon {
        if self.drums[port].is_some() {
            return DeviceIcon::Drums;
        }
        if let Some(style) = self.guitars[port] {
            return DeviceIcon::Guitar(style);
        }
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
    fn changing_the_mapping_on_an_open_joystick_keeps_the_gamepad_layout_separate() {
        let mut profiles = Profiles::default();
        profiles.connect(1, 42, "gamepad");
        profiles.edit(1).unwrap();
        profiles.connect(1, 42, "five-fret:example");
        assert!(profiles.layout(1).is_none());
        profiles.connect(1, 42, "gamepad");
        assert!(profiles.layout(1).is_some());
    }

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
    fn sdl2_uses_the_reported_controller_type_before_the_vendor() {
        for pad in [3, 4, 7] {
            assert_eq!(Family::from_sdl2(pad, 0), Family::DualSense);
        }
        assert_eq!(Family::from_sdl2(0, 0x054c), Family::DualSense);
        assert_eq!(Family::from_sdl2(2, 0x054c), Family::Xbox);
        assert_eq!(Family::from_sdl2(6, 0), Family::Xbox);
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
