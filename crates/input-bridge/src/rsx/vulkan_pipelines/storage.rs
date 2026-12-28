//! Device-independent source recipes. SPIR-V validity and driver caches remain
//! the responsibility of the translator and the Vulkan implementation.
use super::{
    CacheWriter, Catalog, MAX_BYTES, MAX_RECIPES, MAX_SHADER, Recipe, Session, TOPOLOGIES,
};
use std::{
    fs,
    io::{self, Read},
    path::Path,
    sync::Arc,
};
use xxhash_rust::xxh3::xxh3_128;

const MAX_FILE_BYTES: u64 = (MAX_SHADER * 3) as u64;

fn filename(bytes: &[u8]) -> String {
    format!("{:032x}.json", xxh3_128(bytes))
}

fn save(root: &Path, recipe: &Recipe, topology: u32) -> io::Result<()> {
    let bytes = serde_json::to_vec(&(recipe, topology))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Ok(());
    }
    let path = root.join(filename(&bytes));
    let temporary = path.with_extension(format!("{}.part", std::process::id()));
    fs::write(&temporary, bytes)?;
    fs::rename(temporary, path)
}

fn load(root: &Path) -> io::Result<Catalog> {
    let mut catalog = Catalog::default();
    let mut remaining = MAX_BYTES * 2;
    for entry in fs::read_dir(root)?
        .flatten()
        .take(MAX_RECIPES * TOPOLOGIES as usize)
    {
        let path = entry.path();
        if !entry.file_type().is_ok_and(|t| t.is_file())
            || path.extension().is_none_or(|ext| ext != "json")
        {
            continue;
        }
        let Ok(file) = fs::File::open(&path) else {
            continue;
        };
        let mut bytes = Vec::new();
        if file
            .take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .is_err()
        {
            continue;
        }
        if bytes.len() > remaining {
            break;
        }
        remaining -= bytes.len();
        if bytes.len() as u64 <= MAX_FILE_BYTES
            && entry.file_name() == filename(&bytes).as_str()
            && let Ok((recipe, topology)) = serde_json::from_slice(&bytes)
        {
            catalog.restore(recipe, topology);
        }
    }
    Ok(catalog)
}

pub(super) fn open(root: &Path) -> io::Result<Session> {
    let directory = root.join("vulkan-pipelines-v1");
    fs::create_dir_all(&directory)?;
    let catalog = load(&directory)?;
    let writer = CacheWriter::start(
        "vk-recipes",
        128,
        move |(recipe, topology): &(Arc<Recipe>, u32)| save(&directory, recipe, *topology),
    )?;
    Ok(Session { catalog, writer })
}
