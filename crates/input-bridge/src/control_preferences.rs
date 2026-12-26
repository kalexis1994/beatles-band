//! The port owns this file independently of PS3 profiles and saved games.
use crate::{
    Input, controller_profiles::Family, instrument_bindings::InstrumentKeys,
    keyboard_settings::KeyboardSettings,
};
use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::Path};

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Preferences {
    guitar_and_bass: Vec<[u16; 2]>,
    drums: Vec<[u16; 2]>,
    controller_icons: [Option<Family>; 3],
    #[serde(default)]
    gamepads: crate::controller_profiles::SavedLayouts,
}

impl Preferences {
    fn read(input: &Input) -> Self {
        Self {
            guitar_and_bass: input.keyboard.keys(InstrumentKeys::Strings).to_vec(),
            drums: input.keyboard.keys(InstrumentKeys::Drums).to_vec(),
            controller_icons: std::array::from_fn(|i| input.lobby.profiles.port_default(i + 1)),
            gamepads: input.lobby.profiles.saved.clone(),
        }
    }

    fn apply(self, input: &mut Input) -> io::Result<()> {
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
        input.keyboard =
            KeyboardSettings::from_keys(self.guitar_and_bass, self.drums).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Invalid or duplicate gameplay keys",
                )
            })?;
        input.lobby.profiles.saved = self.gamepads;
        for (index, family) in self.controller_icons.into_iter().enumerate() {
            input.lobby.profiles.set_preference(index + 1, family);
        }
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
        input.lobby.profiles.cycle_prompts(1);
        let bytes = serde_json::to_vec(&Preferences::read(&input)).unwrap();
        let mut next = Input::default();
        serde_json::from_slice::<Preferences>(&bytes)
            .unwrap()
            .apply(&mut next)
            .unwrap();
        next.lobby.profiles.connect(1, 4, "serial-two");
        next.lobby.profiles.connect(2, 5, "serial-one");
        assert_eq!(next.gameplay_buttons(1, yellow), green);
        assert_eq!(next.gameplay_buttons(2, red), green);
        assert_eq!(next.lobby.profiles.preference(2), Some(Family::Xbox));
        next.lobby.profiles.reset_buttons(2);
        assert_eq!(next.gameplay_buttons(2, red), red);
        assert_eq!(next.gameplay_buttons(1, yellow), green);
        assert_eq!(next.lobby.profiles.preference(2), Some(Family::Xbox));
    }

    #[test]
    fn legacy_keyboard_and_icon_preferences_load_without_gamepad_maps() {
        let mut value = serde_json::to_value(Preferences::read(&Input::default())).unwrap();
        value.as_object_mut().unwrap().remove("gamepads");
        let loaded: Preferences = serde_json::from_value(value).unwrap();
        assert!(loaded.gamepads.is_empty());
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
        input
            .lobby
            .profiles
            .set_preference(2, Some(Family::DualSense));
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
