//! Content-addressed files allow a session to end without rewriting an index.
use super::{MAX_PIPELINES, MAX_SHADER_BYTES, Recipe};
use crate::{performance::Song, rsx::song_preload};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

const MAX_FILE_BYTES: usize = MAX_SHADER_BYTES * 3;
const FORMAT: &str = "band-pipelines-v1";

pub(super) fn directory() -> Option<PathBuf> {
    if std::env::var_os("RSX_NO_SHADER_DISK_CACHE").is_some()
        || std::env::var_os("BAND_NO_PIPELINE_CACHE").is_some()
    {
        return None;
    }
    let root = std::env::var_os("RSX_SHADER_CACHE_DIR")
        .filter(|path| !path.is_empty())
        .map_or_else(|| PathBuf::from("scratch"), PathBuf::from);
    Some(root.join(FORMAT))
}

fn file_name(bytes: &[u8]) -> String {
    // Corruption check only. The full recipe decides runtime identity.
    let hash = bytes.iter().fold(0xcbf29ce484222325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    });
    format!("{hash:016x}.json")
}

/// Only requested by diagnostic builds with tracing enabled. The writer
/// runs asynchronously, so directory order cannot identify a slow draw.
pub(super) fn trace_file_name(recipe: &Recipe) -> Option<String> {
    let bytes = serde_json::to_vec(recipe).ok()?;
    Some(file_name(&bytes))
}

pub(super) fn load(path: &Path) -> Option<Recipe> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > MAX_FILE_BYTES || path.file_name()?.to_str()? != file_name(&bytes) {
        return None;
    }
    let mut recipe: Recipe = serde_json::from_slice(&bytes).ok()?;
    // Older recipes include parameters inherited from disabled passes.
    super::render_state::normalize(&mut recipe.state.words);
    recipe.valid().then_some(recipe)
}

pub(super) fn visit(
    directory: &Path,
    mut visitor: impl FnMut(Recipe) -> bool,
    mut progress: impl FnMut(usize, usize),
) -> io::Result<usize> {
    fs::create_dir_all(directory)?;
    let mut rejected = 0;
    let entries: Vec<_> = fs::read_dir(directory)?
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|e| e == "json"))
        .take(MAX_PIPELINES)
        .collect();
    let total = entries.len();
    progress(0, total);
    for (index, entry) in entries.into_iter().enumerate() {
        if entry.file_type().is_ok_and(|kind| kind.is_file())
            && let Some(recipe) = load(&entry.path())
        {
            if !visitor(recipe) {
                break;
            }
        } else {
            rejected += 1;
        }
        // A rejected file also completes one unit of work on this launch.
        progress(index + 1, total);
    }
    Ok(rejected)
}

pub(super) fn save(directory: &Path, recipe: &Recipe) -> io::Result<()> {
    let bytes = serde_json::to_vec(recipe)?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Pipeline recipe exceeds cache limit",
        ));
    }
    let path = directory.join(file_name(&bytes));
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temporary, bytes)?;
    fs::rename(temporary, path)
}

pub(super) type Writer = super::super::cache_writer::CacheWriter<(Option<Song>, Recipe)>;

pub(super) fn start_writer(directory: PathBuf) -> io::Result<Writer> {
    Writer::start("pipeline-cache", 128, move |(song, entry)| {
        if let Some(song) = song {
            let path = song_preload::directory(&directory, *song);
            fs::create_dir_all(&path)?;
            save(&path, entry)
        } else {
            save(&directory, entry)
        }
    })
}
