//! A saved microphone is a preference for the next free slot. It never
//! claims a singer or replaces an active microphone.
use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::PathBuf, sync::LazyLock};
#[allow(unsafe_code)]
mod backend;
mod microphone;
#[cfg(any(windows, target_os = "linux", test))]
mod multistream;
pub(crate) use microphone::{InputMeter, Reading};
mod outputs;
pub(crate) use outputs::Outputs;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    pub output: Option<String>,
    pub microphone: Option<u64>,
    pub monitor: bool,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    microphone_volumes: std::collections::BTreeMap<u64, u16>,
}

fn path() -> PathBuf {
    env::var_os("BAND_CONTROLS_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("controls.json"))
        .with_file_name("audio.json")
}

fn load() -> io::Result<Settings> {
    let file = fs::File::open(path())?;
    if file.metadata()?.len() > 8192 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Oversized audio settings",
        ));
    }
    Ok(serde_json::from_reader(file)?)
}

static STARTUP: LazyLock<Settings> = LazyLock::new(|| {
    load().unwrap_or_else(|e| {
        if e.kind() != io::ErrorKind::NotFound {
            eprintln!("[audio] Cannot read settings: {e}");
        }
        Settings::default()
    })
});

pub(crate) fn startup() -> Settings {
    STARTUP.clone()
}

impl Settings {
    pub fn save(&self, input: &mut crate::Input) -> io::Result<()> {
        let file = path();
        let pending = file.with_extension(format!("json.{}.tmp", std::process::id()));
        fs::write(&pending, serde_json::to_vec_pretty(self)?)?;
        fs::rename(pending, file)?;
        backend::apply(self, &input.audio);
        input.lobby.microphones.prefer(self.microphone);
        input.audio.clone_from(self);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_do_not_monitor_or_override_devices() {
        assert_eq!(
            serde_json::from_str::<Settings>("{}").unwrap(),
            Settings {
                output: None,
                microphone: None,
                monitor: false,
                microphone_volumes: Default::default(),
            }
        );
        let settings = Settings {
            output: Some("device-2".into()),
            microphone: Some(u64::MAX),
            monitor: true,
            microphone_volumes: [(u64::MAX, 125)].into(),
        };
        assert_eq!(
            serde_json::from_slice::<Settings>(&serde_json::to_vec(&settings).unwrap()).unwrap(),
            settings
        );
    }
}
