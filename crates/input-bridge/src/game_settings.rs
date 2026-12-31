use serde::{Deserialize, Serialize};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GameOption {
    SkipIntro,
    GuitarEffects,
}

impl GameOption {
    pub const ALL: [Self; 2] = [Self::SkipIntro, Self::GuitarEffects];
}

#[derive(Default, Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    skip_intro: bool,
    guitar_effects: bool,
}

#[derive(Default)]
pub(crate) struct GameSettings {
    current: Preferences,
    saved: Preferences,
    edited: Option<GameOption>,
    pub failed: Option<GameOption>,
}

impl GameSettings {
    pub fn load() -> Self {
        let saved = load();
        Self {
            current: saved,
            saved,
            ..Self::default()
        }
    }

    pub fn enabled(&self, option: GameOption) -> bool {
        match option {
            GameOption::SkipIntro => self.current.skip_intro,
            GameOption::GuitarEffects => self.current.guitar_effects,
        }
    }

    pub fn toggle(&mut self, option: GameOption) {
        let value = match option {
            GameOption::SkipIntro => &mut self.current.skip_intro,
            GameOption::GuitarEffects => &mut self.current.guitar_effects,
        };
        *value = !*value;
        self.edited = Some(option);
        self.failed = None;
    }

    fn take_change(&mut self) -> Option<(Preferences, GameOption)> {
        Some((self.current, self.edited.take()?))
    }

    fn finish(&mut self, value: Preferences, option: GameOption, success: bool) {
        if success {
            self.saved = value;
        } else if self.edited.is_none() {
            self.current = self.saved;
            self.failed = Some(option);
        }
    }
}

fn path() -> Option<PathBuf> {
    env::var_os("BAND_CONTROLS_FILE").map(|p| PathBuf::from(p).with_file_name("game.json"))
}

fn read(path: &Path) -> io::Result<Preferences> {
    let file = fs::File::open(path)?;
    if file.metadata()?.len() > 4096 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Oversized game settings",
        ));
    }
    Ok(serde_json::from_reader(file)?)
}

fn load() -> Preferences {
    let Some(path) = path() else {
        return Preferences::default();
    };
    read(&path).unwrap_or_else(|error| {
        if error.kind() != io::ErrorKind::NotFound {
            eprintln!("[settings] Cannot read game settings: {error}");
        }
        Preferences::default()
    })
}

fn persist(path: &Path, value: Preferences) -> io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::other("Missing settings directory"))?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    serde_json::to_writer_pretty(&mut file, &value)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

pub(crate) fn save_changes() {
    let Some((value, option)) = crate::state().game_settings.take_change() else {
        return;
    };
    let result = path()
        .ok_or_else(|| io::Error::other("Missing game settings location"))
        .and_then(|path| persist(&path, value));
    crate::state()
        .game_settings
        .finish(value, option, result.is_ok());
    if let Err(error) = result {
        eprintln!("[settings] Cannot save game settings: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_save_restores_both_settings_and_identifies_the_row() {
        let mut settings = GameSettings::default();
        settings.toggle(GameOption::SkipIntro);
        let (snapshot, option) = settings.take_change().unwrap();
        settings.finish(snapshot, option, true);
        settings.toggle(GameOption::GuitarEffects);
        let (snapshot, option) = settings.take_change().unwrap();
        settings.finish(snapshot, option, false);
        assert!(settings.enabled(GameOption::SkipIntro));
        assert!(!settings.enabled(GameOption::GuitarEffects));
        assert_eq!(settings.failed, Some(GameOption::GuitarEffects));
    }

    #[test]
    fn old_profiles_default_to_original_audio_and_preserve_the_intro_choice() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let file = root.path().join("game.json");
        fs::write(&file, "{}")?;
        assert_eq!(read(&file)?, Preferences::default());
        fs::write(&file, r#"{"skip_intro":true}"#)?;
        let mut settings = read(&file)?;
        assert!(settings.skip_intro && !settings.guitar_effects);
        for value in [true, false] {
            settings.guitar_effects = value;
            persist(&file, settings)?;
            assert_eq!(read(&file)?, settings);
        }
        fs::write(&file, [0; 4097])?;
        assert!(read(&file).is_err());
        Ok(())
    }
}
