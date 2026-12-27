//! Offline display preferences. Keep this file independent of PS3 save data.
use serde::{Deserialize, Serialize};
use std::ffi::CString;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, RwLock};
use std::{env, fs};

pub(super) const NAME_BYTES: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(super) enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "es")]
    Spanish,
    #[serde(rename = "fr")]
    French,
    #[serde(rename = "de")]
    German,
    #[serde(rename = "it")]
    Italian,
}

impl Language {
    const ALL: [Self; 5] = [
        Self::English,
        Self::Spanish,
        Self::French,
        Self::German,
        Self::Italian,
    ];

    pub fn from_symbol(symbol: [u8; 4]) -> Self {
        Self::ALL
            .into_iter()
            .find(|lang| lang.symbol() == symbol)
            .unwrap_or(Self::English)
    }

    pub fn symbol(self) -> [u8; 4] {
        match self {
            Self::English => *b"eng\0",
            Self::Spanish => *b"esl\0",
            Self::French => *b"fre\0",
            Self::German => *b"deu\0",
            Self::Italian => *b"ita\0",
        }
    }

    pub fn code(self) -> &'static std::ffi::CStr {
        match self {
            Self::English => c"en",
            Self::Spanish => c"es",
            Self::French => c"fr",
            Self::German => c"de",
            Self::Italian => c"it",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Spanish => "Español",
            Self::French => "Français",
            Self::German => "Deutsch",
            Self::Italian => "Italiano",
        }
    }

    pub fn cycle(self, forward: bool) -> Self {
        let index = Self::ALL
            .iter()
            .position(|&item| item == self)
            .unwrap_or_default();
        let step = if forward { 1 } else { Self::ALL.len() - 1 };
        Self::ALL[(index + step) % Self::ALL.len()]
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
pub(super) struct Profile {
    pub language: Language,
    pub player_name: String,
}

pub(super) fn allowed(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, ' ' | '-' | '_' | '.' | '\'')
}

impl Profile {
    pub fn valid(&self) -> bool {
        self.player_name.len() <= NAME_BYTES
            && self.player_name.trim() == self.player_name
            && self.player_name.chars().all(allowed)
            && self.player_name.chars().any(char::is_alphanumeric)
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let mut bytes = Vec::new();
        fs::File::open(path)?.take(4097).read_to_end(&mut bytes)?;
        if bytes.len() <= 4096 {
            let profile: Self = serde_json::from_slice(&bytes)?;
            if profile.valid() {
                return Ok(profile);
            }
        }
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid local player profile",
        ))
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if !self.valid() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid player name",
            ));
        }
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        let bytes = serde_json::to_vec_pretty(self)?;
        let mut file = fs::File::create(&temp)?;
        let result = file.write_all(&bytes).and_then(|_| file.sync_all());
        drop(file);
        result
            .and_then(|_| fs::rename(&temp, path))
            .inspect_err(|_| {
                let _ = fs::remove_file(temp);
            })
    }

    pub fn publish_name(&self) {
        if let Ok(name) = CString::new(self.player_name.as_bytes()) {
            PLAYER_NAME.replace(name);
        }
    }
}

/// A reader keeps its snapshot alive while the input thread publishes edits.
#[derive(Default)]
pub(super) struct PlayerName(RwLock<Option<Arc<CString>>>);

impl PlayerName {
    pub fn replace(&self, name: CString) {
        *self.0.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(name));
    }

    pub fn snapshot(&self) -> Option<Arc<CString>> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

pub(super) static PLAYER_NAME: PlayerName = PlayerName(RwLock::new(None));

pub(super) static PATH: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
    env::var_os("BAND_PROFILE_FILE")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("BAND_CONTROLS_FILE")
                .map(|path| PathBuf::from(path).with_file_name("profile.json"))
        })
});

pub(super) static SAVED: LazyLock<Option<Profile>> = LazyLock::new(|| {
    let path = PATH.as_deref()?;
    match Profile::load(path) {
        Ok(profile) => {
            profile.publish_name();
            Some(profile)
        }
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                eprintln!("[profile] Cannot read {}: {error}", path.display());
            }
            None
        }
    }
});
