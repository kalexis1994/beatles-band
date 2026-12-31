use super::Mapping;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    env,
    fs::File,
    io::{self, Read},
    path::PathBuf,
};

#[derive(Default)]
pub(in crate::gamepads) struct Profiles(HashMap<[u8; 16], Mapping>);

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    guid: String,
    mapping: Mapping,
}

impl Profiles {
    pub(in crate::gamepads) fn path() -> PathBuf {
        env::var_os("BAND_CONTROLS_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("controls.json"))
            .with_file_name("guitars.json")
    }

    pub(in crate::gamepads) fn load() -> Self {
        let path = Self::path();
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

    /// Re-read before editing so a broken file cannot be replaced with an
    /// empty fallback. Publish only after the replacement succeeds.
    pub(in crate::gamepads) fn save(
        path: &std::path::Path,
        guid: [u8; 16],
        mapping: Option<Mapping>,
    ) -> io::Result<Self> {
        use std::io::Write;
        let mut profiles = match File::open(path) {
            Ok(file) => Self::read(file)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(error) => return Err(error),
        };
        if let Some(layout) = mapping {
            layout
                .validate(256, 256, 256)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
            profiles.0.insert(guid, layout);
        } else {
            profiles.0.remove(&guid);
        }
        let mut entries: Vec<_> = profiles
            .0
            .iter()
            .map(|(&key, &mapping)| Entry {
                guid: format!("{:032x}", u128::from_be_bytes(key)),
                mapping,
            })
            .collect();
        entries.sort_by(|a, b| a.guid.cmp(&b.guid));
        let bytes = serde_json::to_vec_pretty(&entries)?;
        Self::read(bytes.as_slice())?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(std::path::Path::new("."));
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(&bytes)?;
        file.persist(path).map_err(|error| error.error)?;
        Ok(profiles)
    }

    pub(in crate::gamepads) fn find(&self, guid: [u8; 16]) -> Option<Mapping> {
        self.0.get(&guid).copied()
    }
}
