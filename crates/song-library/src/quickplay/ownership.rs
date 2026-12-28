//! CCF0001 is also a standard manual installation path. Refuse to replace a
//! generated pack if someone has since added files or edited its catalog.
use super::{CUSTOM, MARKER};
use std::{fs, io, path::Path, time::UNIX_EPOCH};

pub(super) fn mark(directory: &Path, name: &str) -> io::Result<()> {
    let contents = if name == CUSTOM {
        inventory(directory)?
    } else {
        String::new()
    };
    fs::write(directory.join(MARKER), contents)
}

pub(super) fn can_replace(directory: &Path, name: &str) -> io::Result<bool> {
    let marker = directory.join(MARKER);
    if !directory.symlink_metadata()?.is_dir()
        || !marker.symlink_metadata().is_ok_and(|m| m.is_file())
    {
        return Ok(false);
    }
    if name != CUSTOM {
        return Ok(true);
    }
    let current = inventory(directory)?;
    Ok(marker.metadata()?.len() == current.len() as u64 && fs::read_to_string(marker)? == current)
}

fn inventory(root: &Path) -> io::Result<String> {
    let mut entries = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for item in fs::read_dir(directory)? {
            let item = item?;
            let path = item.path();
            let relative = path.strip_prefix(root).map_err(io::Error::other)?;
            let name = relative.to_str().ok_or(io::ErrorKind::InvalidData)?;
            let kind = item.file_type()?;
            if kind.is_dir() && relative.components().count() <= 3 {
                entries.push(format!("dir {name}"));
                pending.push(path);
                continue;
            }
            if !kind.is_file() {
                return Err(io::Error::other("Unexpected entry in generated content"));
            }
            // The runtime may create a sibling cache on the first song load.
            if name == MARKER
                || (name.ends_with(".mid.edat.dec") && path.with_extension("").is_file())
            {
                continue;
            }
            let metadata = item.metadata()?;
            let modified = metadata
                .modified()?
                .duration_since(UNIX_EPOCH)
                .map_err(io::Error::other)?;
            entries.push(format!("{} {} {name}", metadata.len(), modified.as_nanos()));
        }
    }
    entries.sort_unstable();
    Ok(entries.join("\n"))
}
