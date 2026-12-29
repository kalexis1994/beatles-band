//! Build a session snapshot for the game's native USRDIR content scan.
//! Keep the library and saves independent. Only the port's own generated
//! content directories may be replaced, never other installed DLC.
mod content_pack;
mod ownership;
use crate::{Candidate, Problem, archive, catalog, descriptor, list};
use content_pack::{CUSTOM, GENERIC, Snapshot, uses_native_layout};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Cursor, Read},
    path::Path,
};
use zip::ZipArchive;

const MARKER: &str = ".band-imports-v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Published,
    ChartUnavailable,
    PreparationFailed,
}

pub type Report = BTreeMap<(u32, String), Availability>;

/// Route the bounded chart before expanding any audio. Its filename
/// comes from the validated catalog key.
/// Both passes see the same immutable ZIP, even if the library changes.
fn stage_chart(bytes: &[u8], key: &str, directory: &Path) -> Result<std::path::PathBuf, Problem> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    if archive.len() > 128 || archive.offset() != 0 || archive.has_overlapping_entries()? {
        return Err(Problem::InvalidArchive);
    }
    let name = format!("{key}.mid.edat");
    let entry = format!("{key}/{name}");
    let file = archive.by_name(&entry)?;
    let size = file.size();
    if !file.is_file()
        || file.is_symlink()
        || file.encrypted()
        || file.name_raw() != entry.as_bytes()
        || !(257..=archive::EXPANDED_LIMIT).contains(&size)
    {
        return Err(Problem::InvalidAssets);
    }
    let mut source = file.take(size + 1);
    let mut header = [0; 4];
    source.read_exact(&mut header)?;
    if &header != b"NPD\0" {
        return Err(Problem::InvalidAssets);
    }
    fs::create_dir(directory)?;
    let path = directory.join(name);
    let mut output = fs::File::create_new(&path)?;
    std::io::Write::write_all(&mut output, &header)?;
    if io::copy(&mut source, &mut output)? != size - 4 {
        return Err(Problem::InvalidArchive);
    }
    Ok(path)
}

impl Candidate {
    fn prepare(&self, directory: &Path) -> Result<String, Problem> {
        // Candidate::from_bytes has verified every name, expanded size and CRC
        // against these immutable bytes. Never extract arbitrary ZIP paths.
        let key = &self.song.key;
        let mut archive = ZipArchive::new(Cursor::new(&self.bytes))?;
        let mut record = None;
        let chart_name = format!("{key}.mid.edat");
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
            if relative != chart_name {
                let mut output = fs::File::create_new(directory.join(relative))?;
                io::copy(&mut file, &mut output)?;
            }
        }
        record.ok_or(Problem::InvalidDescriptor)
    }
}

fn replace(root: &Path, name: &str, prepared: Option<&Path>) -> Result<(), Problem> {
    let destination = root.join(name);
    let previous = tempfile::tempdir_in(root.parent().ok_or(Problem::InvalidAssets)?)?;
    let backup = previous.path().join(name);
    let exists = destination.try_exists()?;
    if exists {
        if !ownership::can_replace(&destination, name)? {
            if prepared.is_none() && name == CUSTOM {
                return Ok(());
            }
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

/// Prepare the native content scan at boot. Only generic packages use the
/// standalone reader. Native pack charts require the title's load-time context.
pub fn publish(
    library: &Path,
    game_data: &Path,
    readable: impl Fn(&Path) -> bool,
) -> Result<Report, Problem> {
    publish_catalog(library, game_data, readable, None)
}

/// Replace only the native pack, and only when every selected entry can be
/// staged together. Generic packages require the boot-time reader.
pub fn publish_live(
    library: &Path,
    game_data: &Path,
    expected: &[crate::Entry],
) -> Result<Report, Problem> {
    publish_catalog(library, game_data, |_| false, Some(expected))
}

fn publish_catalog(
    library: &Path,
    game_data: &Path,
    readable: impl Fn(&Path) -> bool,
    expected: Option<&[crate::Entry]>,
) -> Result<Report, Problem> {
    let mut report = Report::new();
    if expected.is_none()
        && !library.try_exists()?
        && ![GENERIC, CUSTOM]
            .iter()
            .any(|name| game_data.join(name).join(MARKER).is_file())
    {
        return Ok(report);
    }
    fs::create_dir_all(library)?;
    let _lock = catalog::lock(library)?;
    fs::create_dir_all(game_data)?;
    let build = tempfile::tempdir_in(game_data.parent().ok_or(Problem::InvalidAssets)?)?;
    let mut generic = Snapshot::default();
    let mut custom = Snapshot::default();
    let mut ids = BTreeSet::new();
    let mut keys = BTreeSet::new();
    let entries = list(library)?;
    if let Some(expected) = expected
        && (entries != expected
            || game_data.join(GENERIC).try_exists()?
            || (entries.is_empty()
                && game_data.join(CUSTOM).try_exists()?
                && !ownership::can_replace(&game_data.join(CUSTOM), CUSTOM)?))
    {
        return Err(
            io::Error::other("Live catalog changed or pack cannot be replaced in session").into(),
        );
    }
    for entry in entries {
        let song = entry.song();
        let key = &song.key;
        let mut prepare = || {
            if !ids.insert(song.id) || !keys.insert(key.clone()) {
                return Err(Problem::InvalidDescriptor);
            }
            let bytes = Candidate::read_archive(&library.join(song.filename()))?;
            let work = tempfile::tempdir_in(build.path())?;
            let directory = work.path().join(key);
            let chart = stage_chart(&bytes, key, &directory)?;
            let (name, snapshot) = if uses_native_layout(&chart)? {
                (CUSTOM, &mut custom)
            } else if readable(&chart) {
                (GENERIC, &mut generic)
            } else {
                return Ok(Availability::ChartUnavailable);
            };
            let candidate = Candidate::from_bytes(bytes)?;
            if candidate.song() != song {
                return Err(Problem::InvalidArchive);
            }
            let record = candidate.prepare(&directory)?;
            snapshot.append(&directory, &build.path().join(name), song, &record)?;
            Ok(Availability::Published)
        };
        let status = prepare().unwrap_or_else(|error| {
            eprintln!("[songs] Cannot prepare {key} - {error:?}");
            Availability::PreparationFailed
        });
        eprintln!(
            "[songs] Quickplay {key} chart_title={} - {status:?}",
            song.chart_title_id.as_deref().unwrap_or("unknown")
        );
        report.insert((song.id, key.clone()), status);
    }
    if expected.is_some() {
        if report
            .values()
            .any(|status| *status != Availability::Published)
        {
            return Err(Problem::InvalidAssets);
        }
        custom.finish(game_data, build.path(), CUSTOM)?;
        return Ok(report);
    }
    generic.finish(game_data, build.path(), GENERIC)?;
    if let Err(error) = custom.finish(game_data, build.path(), CUSTOM) {
        eprintln!("[songs] Cannot publish {CUSTOM} - {error:?}");
        for member in custom.members {
            report.insert(member, Availability::PreparationFailed);
        }
    }
    Ok(report)
}
