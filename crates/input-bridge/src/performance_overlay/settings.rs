use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub(super) enum Mode {
    #[default]
    Off,
    Compact,
    Full,
}

impl Mode {
    #[cfg(any(windows, test))]
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Compact,
            Self::Compact => Self::Full,
            Self::Full => Self::Off,
        }
    }
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Corner {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub mode: Mode,
    pub corner: Corner,
    pub scale_percent: u32,
    pub opacity_percent: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Off,
            corner: Corner::TopLeft,
            scale_percent: 100,
            opacity_percent: 86,
        }
    }
}

fn path() -> PathBuf {
    crate::display::preferences::path().with_file_name("performance.json")
}

impl Settings {
    pub fn load() -> Self {
        let Ok(file) = fs::File::open(path()) else {
            return Self::default();
        };
        let settings: Self =
            serde_json::from_reader(std::io::Read::take(file, 4096)).unwrap_or_default();
        #[cfg(target_os = "linux")]
        if settings.mode == Mode::Full {
            return Self {
                mode: Mode::Compact,
                ..settings
            };
        }
        settings
    }

    pub fn save(self) -> io::Result<()> {
        let file = path();
        let pending = file.with_extension(format!("json.{}.tmp", std::process::id()));
        fs::write(&pending, serde_json::to_vec_pretty(&self)?)?;
        fs::rename(pending, file)
    }

    pub fn origin(self, [w, h]: [u32; 2], [width, height]: [u32; 2]) -> [u32; 2] {
        let margin = (h / 60)
            .min(w.saturating_sub(width) / 2)
            .min(h.saturating_sub(height) / 2);
        let right = w.saturating_sub(width + margin);
        let bottom = h.saturating_sub(height + margin);
        match self.corner {
            Corner::TopLeft => [margin, margin],
            Corner::TopRight => [right, margin],
            Corner::BottomLeft => [margin, bottom],
            Corner::BottomRight => [right, bottom],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cycle_and_restore_preferences() {
        let mut prefs = Settings::default();
        for mode in [Mode::Compact, Mode::Full, Mode::Off] {
            prefs.mode = prefs.mode.next();
            assert_eq!(prefs.mode, mode);
            let saved: Settings =
                serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
            assert_eq!(saved.mode, mode);
        }
        prefs.corner = Corner::BottomRight;
        assert_eq!(prefs.origin([1280, 720], [320, 180]), [948, 528]);
    }
}
