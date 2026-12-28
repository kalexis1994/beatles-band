//! Build a session snapshot for the game's native USRDIR content scan.
//! Keep the library and saves independent. Only the port's own generated
//! content directory may be replaced, never other installed DLC.
use crate::{Candidate, Problem, catalog, descriptor, list};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Cursor, Read},
    path::Path,
};
use zip::ZipArchive;

const CONTENT: &str = "band_imports";
const MARKER: &str = ".band-imports-v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Published,
    ChartUnavailable,
    PreparationFailed,
}

pub type Report = BTreeMap<(u32, String), Availability>;

impl Candidate {
    fn prepare(
        &self,
        directory: &Path,
        readable: &impl Fn(&Path) -> bool,
    ) -> Result<Option<String>, Problem> {
        // Candidate::open has verified every name, expanded size and CRC
        // against these immutable bytes. Never extract arbitrary ZIP paths.
        let key = &self.song.key;
        let mut archive = ZipArchive::new(Cursor::new(&self.bytes))?;
        let mut record = None;
        let chart_name = format!("{key}.mid.edat");
        fs::create_dir(directory)?;
        fs::create_dir(directory.join("gen"))?;
        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            if file.is_dir() {
                continue;
            }
            let name = file.name()?.into_owned();
            if name.ends_with(".dta") {
                let mut body = Vec::new();
                file.read_to_end(&mut body)?;
                record =
                    Some(descriptor::quickplay::record(&body).ok_or(Problem::InvalidDescriptor)?);
                continue;
            }
            let relative = name
                .strip_prefix(&format!("{key}/"))
                .ok_or(Problem::InvalidAssets)?;
            let path = directory.join(relative);
            let mut output = fs::File::create_new(&path)?;
            io::copy(&mut file, &mut output)?;
            drop(output);
            if relative == chart_name && !readable(&path) {
                return Ok(None);
            }
        }
        record.map(Some).ok_or(Problem::InvalidDescriptor)
    }
}

fn replace(root: &Path, prepared: Option<&Path>) -> Result<(), Problem> {
    let destination = root.join(CONTENT);
    let previous = tempfile::tempdir_in(root.parent().ok_or(Problem::InvalidAssets)?)?;
    let backup = previous.path().join(CONTENT);
    let exists = destination.try_exists()?;
    if exists {
        if !destination.symlink_metadata()?.is_dir() || !destination.join(MARKER).is_file() {
            return Err(io::Error::other("Unmanaged content directory").into());
        }
        fs::rename(&destination, &backup)?;
    }
    if let Some(prepared) = prepared
        && let Err(error) = fs::rename(prepared, &destination)
    {
        if exists && fs::rename(&backup, &destination).is_err() {
            let path = previous.keep();
            eprintln!(
                "[songs] Previous generated content retained at {}",
                path.display()
            );
        }
        return Err(error.into());
    }
    Ok(())
}

/// Run once before the title scans its game data. The runtime supplies the
/// chart reader. An unavailable chart never invalidates the imported ZIP.
pub fn publish(
    library: &Path,
    game_data: &Path,
    readable: impl Fn(&Path) -> bool,
) -> Result<Report, Problem> {
    let mut report = Report::new();
    if !library.try_exists()? && !game_data.join(CONTENT).try_exists()? {
        return Ok(report);
    }
    fs::create_dir_all(library)?;
    let _lock = catalog::lock(library)?;
    fs::create_dir_all(game_data)?;
    let build = tempfile::tempdir_in(game_data.parent().ok_or(Problem::InvalidAssets)?)?;
    let songs = build.path().join("songs");
    fs::create_dir(&songs)?;
    let mut records = String::new();
    let mut ids = BTreeSet::new();
    let mut keys = BTreeSet::new();
    for entry in list(library)? {
        let song = entry.song();
        let key = &song.key;
        let mut prepare = || {
            if !ids.insert(song.id) || !keys.insert(key.clone()) {
                return Err(Problem::InvalidDescriptor);
            }
            let candidate = Candidate::open(&library.join(song.filename()))?;
            if candidate.song() != song {
                return Err(Problem::InvalidArchive);
            }
            let work = tempfile::tempdir_in(build.path())?;
            let directory = work.path().join(key);
            let Some(record) = candidate.prepare(&directory, &readable)? else {
                return Ok(Availability::ChartUnavailable);
            };
            fs::rename(directory, songs.join(key))?;
            records.push_str(&record);
            Ok(Availability::Published)
        };
        let status = prepare().unwrap_or_else(|error| {
            eprintln!("[songs] Cannot prepare {key} - {error:?}");
            Availability::PreparationFailed
        });
        eprintln!("[songs] Quickplay {key} - {status:?}");
        report.insert((song.id, key.clone()), status);
    }
    if records.is_empty() {
        replace(game_data, None)?;
    } else {
        fs::write(songs.join("songs.dta"), records)?;
        fs::write(build.path().join(MARKER), [])?;
        replace(game_data, Some(build.path()))?;
    }
    Ok(report)
}
