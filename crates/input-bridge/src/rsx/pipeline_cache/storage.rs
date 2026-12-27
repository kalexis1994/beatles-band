//! Content-addressed files allow a session to end without rewriting an index.
use super::{MAX_PIPELINES, MAX_SHADER_BYTES, Recipe};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::mpsc::{self, SyncSender},
    thread::{self, JoinHandle},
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

fn load(path: &Path) -> Option<Recipe> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > MAX_FILE_BYTES || path.file_name()?.to_str()? != file_name(&bytes) {
        return None;
    }
    let recipe: Recipe = serde_json::from_slice(&bytes).ok()?;
    recipe.valid().then_some(recipe)
}

pub(super) fn visit(directory: &Path, mut visitor: impl FnMut(Recipe)) -> io::Result<usize> {
    fs::create_dir_all(directory)?;
    let mut rejected = 0;
    for entry in fs::read_dir(directory)?
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|e| e == "json"))
        .take(MAX_PIPELINES)
    {
        if entry.file_type()?.is_file()
            && let Some(recipe) = load(&entry.path())
        {
            visitor(recipe);
        } else {
            rejected += 1;
        }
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

pub(super) struct Writer {
    sender: Option<SyncSender<Recipe>>,
    worker: Option<JoinHandle<()>>,
}

impl Writer {
    pub(super) fn start(directory: PathBuf) -> io::Result<Self> {
        let (sender, receiver) = mpsc::sync_channel(128);
        let worker = thread::Builder::new()
            .name("pipeline-cache".into())
            .spawn(move || {
                for recipe in receiver {
                    if let Err(error) = save(&directory, &recipe) {
                        eprintln!("[pipelines] Cannot persist pipeline: {error}");
                        break;
                    }
                }
            })?;
        Ok(Self {
            sender: Some(sender),
            worker: Some(worker),
        })
    }

    pub(super) fn queue(&self, recipe: Recipe) -> bool {
        self.sender
            .as_ref()
            .is_some_and(|sender| sender.try_send(recipe).is_ok())
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
