//! Precompile disc shader stages before rendering the first guest frame.
//! The completion index is only a scheduling hint. Native cache hits still
//! require the exact translated HLSL and shader model at pipeline creation.
use crate::rsx::disc_materials::{disc, package};
mod recipe_stages;
mod stages;
#[cfg(test)]
mod tests;

use super::composites::SceneEffects;
pub(super) use recipe_stages::{DXIL, PRESENT, Probe, RecipeCompiler, pixel_source};
use serde::{Deserialize, Serialize};
pub(super) use stages::{Compile, Translate};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    time::{Instant, SystemTime},
};

#[derive(Serialize, Deserialize)]
struct Index {
    effects: SceneEffects,
    build: u64,
    parts: Vec<disc::Part>,
    files: BTreeMap<String, (u64, SystemTime)>,
}

fn inventory(
    root: &Path,
    wanted: impl Fn(&str) -> bool,
) -> io::Result<BTreeMap<String, (u64, SystemTime)>> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if wanted(&name) {
            let metadata = entry.metadata()?;
            if metadata.is_file() && metadata.len() > 0 {
                files.insert(name, (metadata.len(), metadata.modified()?));
            }
        }
    }
    Ok(files)
}

impl Index {
    fn current(
        path: &Path,
        cache: &Path,
        build: u64,
        parts: &[disc::Part],
    ) -> Option<SceneEffects> {
        let read = || -> Option<Self> {
            let file = fs::File::open(path).ok()?;
            serde_json::from_reader(io::BufReader::new(file.take(64 * 1024 * 1024))).ok()
        };
        let index = read()?;
        (index.build == build
            && index.parts == parts
            && !index.files.is_empty()
            && inventory(cache, |name| index.files.contains_key(name))
                .is_ok_and(|files| files == index.files))
        .then_some(index.effects)
    }

    fn save(
        path: &Path,
        cache: &Path,
        build: u64,
        parts: Vec<disc::Part>,
        wanted: HashSet<String>,
        effects: SceneEffects,
    ) -> io::Result<SceneEffects> {
        let files = inventory(cache, |name| wanted.contains(name))?;
        if files.len() != wanted.len() || files.is_empty() {
            return Err(io::Error::other("incomplete shader cache"));
        }
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        let index = Self {
            build,
            parts,
            files,
            effects,
        };
        fs::write(&temp, serde_json::to_vec(&index)?)?;
        fs::rename(temp, path)?;
        Ok(index.effects)
    }
}

pub(super) fn prepare(
    directory: &Path,
    version: u32,
    translate: Translate,
    compile: Compile,
    motion_supported: bool,
    progress: impl FnMut(usize),
) -> (bool, SceneEffects) {
    let Some(root) = std::env::var_os("PS3_VFS_ROOT") else {
        return Default::default();
    };
    if std::env::var_os("BAND_NO_DISC_SHADERS").is_some() {
        return Default::default();
    }
    let cache = std::env::var_os("RSX_SHADER_CACHE_DIR")
        .filter(|p| !p.is_empty())
        .map_or_else(
            || PathBuf::from(format!("scratch/rsx_shader_cache_v{version}")),
            PathBuf::from,
        );
    let root = PathBuf::from(root).join("PS3_GAME/USRDIR/gen");
    let index = directory.join("materials-v1.index");
    match run(
        &root,
        &cache,
        &index,
        translate,
        compile,
        motion_supported,
        progress,
    ) {
        Ok(prepared) => prepared,
        Err(error) => {
            eprintln!("[materials] Cannot prepare disc shaders: {error}");
            (true, SceneEffects::default())
        }
    }
}

fn run(
    root: &Path,
    cache: &Path,
    index: &Path,
    translate: Translate,
    compile: Compile,
    motion_supported: bool,
    mut progress: impl FnMut(usize),
) -> io::Result<(bool, SceneEffects)> {
    let start = Instant::now();
    let build = super::library::build_id()?;
    let parts = disc::parts(root)?;
    if parts.is_empty() {
        return Ok(Default::default());
    }
    if let Some(effects) = Index::current(index, cache, build, &parts) {
        eprintln!(
            "[materials] unchanged startup_ms={}",
            start.elapsed().as_millis()
        );
        return Ok((false, effects));
    }
    progress(0);
    let candidates = disc::scan(root, &parts, |percent| progress(percent / 10))?;
    let packages: Vec<_> = candidates
        .iter()
        .filter_map(|data| package::parse(data))
        .collect();
    let total = packages.iter().map(Vec::len).sum::<usize>();
    if total == 0 {
        return Err(io::Error::other("no valid S3SP packages"));
    }
    let count = packages.len();
    let stages = stages::Stages::translate(
        packages.into_iter().flatten(),
        translate,
        motion_supported,
        |done| progress(10 + done * 10 / total),
    );
    drop(candidates);
    eprintln!(
        "[materials] packages={count} families={} entries={total} variants={} rejected={}",
        stages.families, stages.variants, stages.rejected
    );
    let results = stages.compile(compile, |done, total| {
        progress(20 + done * 70 / total.max(1))
    });
    eprintln!(
        "[materials] bytecode={} compiled={} failed={} startup_ms={}",
        results.files.len(),
        results.compiled,
        results.failed,
        start.elapsed().as_millis()
    );
    let effects = if stages.rejected == 0 && results.failed == 0 {
        if let Some(parent) = index.parent() {
            fs::create_dir_all(parent)?;
        }
        Index::save(index, cache, build, parts, results.files, stages.effects)?
    } else {
        SceneEffects::default()
    };
    Ok((true, effects))
}
