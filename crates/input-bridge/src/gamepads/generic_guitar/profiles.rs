use super::Mapping;
use serde::Deserialize;
use std::{
    collections::HashMap,
    env,
    fs::File,
    io::{self, Read},
    path::PathBuf,
};

#[derive(Default)]
pub(in crate::gamepads) struct Profiles(HashMap<[u8; 16], Mapping>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    guid: String,
    mapping: Mapping,
}

impl Profiles {
    pub(in crate::gamepads) fn load() -> Self {
        let path = env::var_os("BAND_CONTROLS_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("controls.json"))
            .with_file_name("guitars.json");
        match File::open(&path).and_then(Self::read) {
            Ok(profiles) => profiles,
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    eprintln!("[guitar] Cannot load {}: {error}", path.display());
                }
                Self::default()
            }
        }
    }

    pub(in crate::gamepads) fn read(file: impl Read) -> io::Result<Self> {
        const LIMIT: u64 = 64 * 1024;
        let mut bytes = Vec::new();
        file.take(LIMIT + 1).read_to_end(&mut bytes)?;
        if bytes.len() > LIMIT as usize {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "guitar profiles exceed 64 KiB",
            ));
        }
        let mut profiles = HashMap::new();
        for Entry { guid, mapping } in serde_json::from_slice::<Vec<Entry>>(&bytes)? {
            if guid.len() != 32 || !guid.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "expected 32 hexadecimal GUID digits",
                ));
            }
            let key = u128::from_str_radix(&guid, 16)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
                .to_be_bytes();
            if key == [0; 16] || profiles.insert(key, mapping).is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "empty or duplicate joystick GUID",
                ));
            }
        }
        Ok(Self(profiles))
    }

    pub(in crate::gamepads) fn find(&self, guid: [u8; 16]) -> Option<Mapping> {
        self.0.get(&guid).copied()
    }
}
