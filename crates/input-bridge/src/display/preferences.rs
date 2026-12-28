use super::Settings;
use std::{env, fs, io, path::PathBuf};

pub(crate) fn path() -> PathBuf {
    env::var_os("BAND_DISPLAY_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::var_os("BAND_CONTROLS_FILE")
                .map(|p| PathBuf::from(p).with_file_name("display.json"))
                .unwrap_or_else(|| PathBuf::from("display.json"))
        })
}

fn load() -> io::Result<Settings> {
    let file = fs::File::open(path())?;
    if file.metadata()?.len() > 4096 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Oversized display settings",
        ));
    }
    Ok(serde_json::from_reader(file)?)
}

pub(super) fn save(settings: Settings) -> io::Result<()> {
    let file = path();
    let pending = file.with_extension(format!("json.{}.tmp", std::process::id()));
    fs::write(&pending, serde_json::to_vec_pretty(&settings)?)?;
    fs::rename(pending, file)
}

pub(super) fn startup_settings() -> Settings {
    load().unwrap_or_else(|e| {
        if e.kind() != io::ErrorKind::NotFound {
            eprintln!("[display] Cannot read settings: {e}");
        }
        Settings::default()
    })
}
