//! Scan shared recipes first, then known songs. The filename selects a
//! candidate. Only full Recipe equality can reuse an in-memory handle.
use super::{MAX_PIPELINES, Recipe, storage};
use crate::performance::Song;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const MAX_ENTRIES: usize = MAX_PIPELINES * 4;
const MAX_SONGS: usize = 1024;

#[derive(Default)]
pub(super) struct Report {
    pub songs: usize,
    pub rejected: usize,
    pub overflow: bool,
}

fn song_folder(name: &str) -> bool {
    let Some(symbol) = name.strip_prefix("song-") else {
        return false;
    };
    let mut bytes = [0; 64];
    if symbol.len() >= bytes.len() {
        return false;
    }
    bytes[..symbol.len()].copy_from_slice(symbol.as_bytes());
    Song::parse(bytes).is_some()
}

fn append(directory: &Path, paths: &mut Vec<PathBuf>, report: &mut Report) -> io::Result<()> {
    let start = paths.len();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() || !entry.path().extension().is_some_and(|e| e == "json") {
            continue;
        }
        if paths.len() >= MAX_ENTRIES {
            report.overflow = true;
            break;
        }
        paths.push(entry.path());
    }
    paths[start..].sort_unstable();
    Ok(())
}

/// Reserve space before starting any workers. Preserve shared-first discovery
/// order even when different song directories contain identical recipes.
pub(super) fn plan(
    directory: &Path,
    progress: impl FnMut(usize, usize),
) -> io::Result<(Report, Vec<Recipe>)> {
    let mut pending = super::Prepared::new();
    let report = visit(
        directory,
        |recipe| {
            if pending.pipelines.contains_key(&recipe) {
                return true;
            }
            if !pending.can_fit(&recipe) {
                return false;
            }
            pending.insert(recipe, pending.pipelines.len());
            true
        },
        progress,
    )?;
    let mut ordered: Vec<_> = pending.pipelines.into_iter().collect();
    ordered.sort_unstable_by_key(|(_, index)| *index);
    Ok((
        report,
        ordered.into_iter().map(|(recipe, _)| recipe).collect(),
    ))
}

pub(super) fn visit(
    directory: &Path,
    mut prepare: impl FnMut(Recipe) -> bool,
    mut progress: impl FnMut(usize, usize),
) -> io::Result<Report> {
    fs::create_dir_all(directory)?;
    let mut report = Report::default();
    let mut paths = Vec::new();
    append(directory, &mut paths, &mut report)?;
    let songs = directory.join("songs");
    if songs.symlink_metadata().is_ok_and(|meta| meta.is_dir()) {
        let mut folders = Vec::new();
        for entry in fs::read_dir(songs)?.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir())
                && entry.file_name().to_str().is_some_and(song_folder)
            {
                if folders.len() >= MAX_SONGS {
                    report.overflow = true;
                    break;
                }
                folders.push(entry.path());
            }
        }
        folders.sort_unstable();
        for folder in folders {
            report.songs += 1;
            if let Err(error) = append(&folder, &mut paths, &mut report) {
                report.overflow = true;
                eprintln!("[pipelines] Cannot scan song cache: {error}");
            }
        }
    }
    let total = paths.len();
    progress(0, total);
    for (index, path) in paths.iter().enumerate() {
        if let Some(recipe) = storage::load(path) {
            if !prepare(recipe) {
                report.overflow = true;
            }
        } else {
            report.rejected += 1;
        }
        progress(index + 1, total);
    }
    Ok(report)
}
