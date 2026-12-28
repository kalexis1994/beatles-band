//! The port owns this file independently of PS3 profiles and saved games.
use crate::{Input, instrument_bindings::InstrumentKeys, keyboard_settings::KeyboardSettings};
use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::Path};

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Preferences {
    guitar_and_bass: Vec<[u16; 2]>,
    drums: Vec<[u16; 2]>,
    #[serde(default)]
    gamepads: crate::controller_profiles::SavedLayouts,
    #[serde(default)]
    midi: crate::midi_profiles::Profiles,
}

impl Preferences {
    fn read(input: &Input) -> Self {
        Self {
            guitar_and_bass: input.keyboard.keys(InstrumentKeys::Strings).to_vec(),
            drums: input.keyboard.keys(InstrumentKeys::Drums).to_vec(),
            gamepads: input.lobby.profiles.saved.clone(),
            midi: input.midi_profiles.clone(),
        }
    }

    fn apply(self, input: &mut Input) -> io::Result<()> {
        if self.midi.keys().any(|key| key.trim().is_empty()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Empty MIDI endpoint ID",
            ));
        }
        if self
            .gamepads
            .iter()
            .any(|(key, layout)| key.is_empty() || !layout.valid())
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid gamepad profile",
            ));
        }
        if self.midi.values().any(|profile| !profile.bindings.valid()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid MIDI bindings",
            ));
        }
        input.keyboard =
            KeyboardSettings::from_keys(self.guitar_and_bass, self.drums).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Invalid or duplicate gameplay keys",
                )
            })?;
        input.lobby.profiles.saved = self.gamepads;
        input.midi_profiles = self.midi;
        input.midi.refresh(&input.midi_profiles);
        Ok(())
    }

    fn load(path: &Path) -> io::Result<Self> {
        let file = fs::File::open(path)?;
        if file.metadata()?.len() > 1024 * 1024 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Oversized controls file",
            ));
        }
        Ok(serde_json::from_reader(file)?)
    }

    fn save(&self, path: &Path) -> io::Result<()> {
        let temp = path.with_extension(format!("json.{}.tmp", std::process::id()));
        let bytes = serde_json::to_vec_pretty(self)?;
        fs::write(&temp, bytes)?;
        fs::rename(temp, path)
    }
}

pub(super) fn restore(input: &mut Input) {
    let Some(path) = env::var_os("BAND_CONTROLS_FILE") else {
        return;
    };
    if let Err(error) = Preferences::load(Path::new(&path)).and_then(|prefs| prefs.apply(input))
        && error.kind() != io::ErrorKind::NotFound
    {
        eprintln!("[options] Cannot load controls: {error}");
    }
}

pub(super) fn save_changes() {
    let preferences = {
        let mut input = crate::state();
        if !std::mem::take(&mut input.controls_changed) {
            return;
        }
        Preferences::read(&input)
    };
    if let Some(path) = env::var_os("BAND_CONTROLS_FILE")
        && let Err(error) = preferences.save(Path::new(&path))
    {
        eprintln!("[options] Cannot save controls: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn midi_profiles_persist_both_modes_and_reject_invalid_channel_data() {
        use crate::midi_profiles::Assignment;
        let mut input = Input::default();
        let port = input.midi_profiles.entry("usb-a".into()).or_default();
        port.per_channel = true;
        port.all = Assignment::Bass;
        port.channels[9] = Assignment::Drums;
        input.midi_profiles.entry("usb-b".into()).or_default().all = Assignment::Guitar;
        let mut json = serde_json::to_value(Preferences::read(&input)).unwrap();
        let mut restored = Input::default();
        serde_json::from_value::<Preferences>(json.clone())
            .unwrap()
            .apply(&mut restored)
            .unwrap();
        assert_eq!(restored.midi_profiles, input.midi_profiles);
        let mut invalid = json.clone();
        invalid["midi"]["usb-a"]["bindings"]["general"][0][0] = serde_json::json!({"note":128});
        assert!(
            serde_json::from_value::<Preferences>(invalid)
                .unwrap()
                .apply(&mut restored)
                .is_err()
        );
        assert_eq!(restored.midi_profiles, input.midi_profiles);
        json["midi"]["usb-a"]
            .as_object_mut()
            .unwrap()
            .remove("bindings");
        serde_json::from_value::<Preferences>(json.clone())
            .unwrap()
            .apply(&mut restored)
            .unwrap();
        assert_eq!(restored.midi_profiles, input.midi_profiles);
        json["midi"]["usb-a"]["channels"][0] = "not_an_instrument".into();
        assert!(serde_json::from_value::<Preferences>(json.clone()).is_err());
        json["midi"]["usb-a"]["channels"] = serde_json::json!(["drums"]);
        assert!(serde_json::from_value::<Preferences>(json).is_err());
    }

    #[test]
    fn gamepad_profiles_survive_reordering_and_restore_only_the_selected_unit() {
        use input_prompts::controls::Button;
        let mut input = Input::default();
        let red = Button::Circle as u16;
        let green = Button::Cross as u16;
        let yellow = Button::Triangle as u16;
        for (port, name, button) in [(1, "serial-one", red), (2, "serial-two", yellow)] {
            input.lobby.profiles.connect(port, port as u32, name);
            input
                .lobby
                .profiles
                .edit(port)
                .unwrap()
                .assign(InstrumentKeys::Strings, 0, button);
        }
        // Legacy icon choices must not mask the connected controller's family.
        let mut json = serde_json::to_value(Preferences::read(&input)).unwrap();
        json["controller_icons"] = serde_json::json!([null, "xbox", null]);
        json["gamepads"]["serial-one#1"]["icons"] = "xbox".into();
        let bytes = serde_json::to_vec(&json).unwrap();
        let mut next = Input::default();
        serde_json::from_slice::<Preferences>(&bytes)
            .unwrap()
            .apply(&mut next)
            .unwrap();
        next.lobby.profiles.connect(1, 4, "serial-two");
        next.lobby.profiles.connect(2, 5, "serial-one");
        next.lobby
            .profiles
            .identify(2, crate::controller_profiles::Family::DualSense);
        assert_eq!(next.gameplay_buttons(1, yellow), green);
        assert_eq!(next.gameplay_buttons(2, red), green);
        assert_eq!(
            next.lobby.profiles.prompts(2),
            input_prompts::controls::Device::DualSense
        );
        next.lobby.profiles.reset_buttons(2);
        assert_eq!(next.gameplay_buttons(2, red), red);
        assert_eq!(next.gameplay_buttons(1, yellow), green);
        assert_eq!(
            next.lobby.profiles.prompts(2),
            input_prompts::controls::Device::DualSense
        );
    }

    #[test]
    fn legacy_keyboard_and_icon_preferences_load_without_gamepad_maps() {
        let mut value = serde_json::to_value(Preferences::read(&Input::default())).unwrap();
        value.as_object_mut().unwrap().remove("gamepads");
        value.as_object_mut().unwrap().remove("midi");
        let loaded: Preferences = serde_json::from_value(value).unwrap();
        assert!(loaded.gamepads.is_empty());
        assert!(loaded.midi.is_empty());
    }
    #[test]
    fn preferences_round_trip_and_corrupt_bindings_do_not_replace_live_controls() {
        let mut input = Input::default();
        input.keyboard.listening = Some((
            InstrumentKeys::Strings,
            0,
            crate::keyboard_settings::Column::Alternate,
        ));
        input.keyboard.capture(75);
        let saved = Preferences::read(&input);
        let encoded = serde_json::to_vec(&saved).unwrap();
        let mut restored = Input::default();
        serde_json::from_slice::<Preferences>(&encoded)
            .unwrap()
            .apply(&mut restored)
            .unwrap();
        assert_eq!(Preferences::read(&restored), saved);
        for invalid in [
            vec![[112, 65]; 5],
            vec![[112, 65]],
            vec![[112, 65], [113, 83], [114, 68], [115, 70], [116, 27]],
        ] {
            let mut damaged = Preferences::read(&Input::default());
            damaged.drums = invalid;
            assert!(damaged.apply(&mut restored).is_err());
            assert_eq!(Preferences::read(&restored), saved);
        }
    }
}
