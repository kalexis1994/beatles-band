//! The port owns this file independently of PS3 profiles and saved games.
use crate::{
    Input,
    controller_profiles::Family,
    keyboard_settings::{InstrumentKeys, KeyboardSettings},
};
use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::Path};

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Preferences {
    guitar_and_bass: Vec<[u16; 2]>,
    drums: Vec<[u16; 2]>,
    controller_icons: [Option<Family>; 3],
}

impl Preferences {
    fn read(input: &Input) -> Self {
        Self {
            guitar_and_bass: input.keyboard.keys(InstrumentKeys::Strings).to_vec(),
            drums: input.keyboard.keys(InstrumentKeys::Drums).to_vec(),
            controller_icons: std::array::from_fn(|i| input.lobby.profiles.preference(i + 1)),
        }
    }

    fn apply(self, input: &mut Input) -> io::Result<()> {
        input.keyboard =
            KeyboardSettings::from_keys(self.guitar_and_bass, self.drums).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Invalid or duplicate gameplay keys",
                )
            })?;
        for (index, family) in self.controller_icons.into_iter().enumerate() {
            input.lobby.profiles.set_preference(index + 1, family);
        }
        Ok(())
    }

    fn load(path: &Path) -> io::Result<Self> {
        let file = fs::File::open(path)?;
        if file.metadata()?.len() > 4096 {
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
