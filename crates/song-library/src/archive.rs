use super::{Problem, Song, descriptor};
use std::collections::BTreeMap;
use std::io::{self, Cursor, Read};
use zip::ZipArchive;

pub(super) const LIMIT: u64 = 128 * 1024 * 1024;
pub(super) const EXPANDED_LIMIT: u64 = 2 * LIMIT;
const COVER_LIMIT: u64 = 256 * 1024;

// The public NPD content ID starts at byte 16 and has the form
// PPnnnn-TTTTnnnnn_nn-.... A missing or foreign ID is never a reason
// to reject the package. Only the runtime can decide availability.
fn chart_title_id<R: Read + io::Seek>(archive: &mut ZipArchive<R>, key: &str) -> Option<String> {
    let mut entry = archive.by_name(&format!("{key}/{key}.mid.edat")).ok()?;
    let mut prefix = [0; 36];
    entry.read_exact(&mut prefix).ok()?;
    let id = &prefix[23..32];
    if !prefix.starts_with(b"NPD\0")
        || prefix[22] != b'-'
        || prefix[32] != b'_'
        || prefix[35] != b'-'
        || !id[..4].iter().all(u8::is_ascii_uppercase)
        || !id[4..].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    Some(std::str::from_utf8(id).ok()?.to_owned())
}

/// Already imported archives need only metadata and the optional thumbnail
/// for browsing. Never inflate song audio while listing a library.
pub(super) fn summary(file: std::fs::File) -> Result<Song, Problem> {
    if file.metadata()?.len() > LIMIT {
        return Err(Problem::TooLarge);
    }
    let mut archive = ZipArchive::new(file)?;
    if archive.len() > 128 {
        return Err(Problem::InvalidArchive);
    }
    let mut song = None;
    let mut cover = None;
    for index in 0..archive.len() {
        let file = archive.by_index(index)?;
        let name = file.name()?.into_owned();
        let descriptor = name.ends_with(".dta") && !name.contains('/');
        if !descriptor && !name.ends_with("_keep.png_ps3") {
            continue;
        }
        let limit = if descriptor {
            DESCRIPTOR_LIMIT
        } else {
            COVER_LIMIT
        };
        let mut bytes = Vec::new();
        file.take(limit + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(Problem::TooLarge);
        }
        if descriptor {
            if song.is_some() {
                return Err(Problem::InvalidDescriptor);
            }
            song = Some(descriptor::read(&bytes).ok_or(Problem::InvalidDescriptor)?);
        } else {
            cover = Some((name, super::Cover::read(&bytes)));
        }
    }
    let mut song = song.ok_or(Problem::InvalidDescriptor)?;
    let key = &song.key;
    song.chart_title_id = chart_title_id(&mut archive, key);
    if let Some((name, image)) = cover
        && name == format!("{key}/gen/{key}_keep.png_ps3")
    {
        song.cover = image
    }
    Ok(song)
}

const DESCRIPTOR_LIMIT: u64 = 128 * 1024;

fn safe(name: &str) -> bool {
    name.len() <= 180
        && name
            .strip_suffix('/')
            .unwrap_or(name)
            .split('/')
            .all(|part| {
                !part.is_empty()
                    && !part.starts_with('.')
                    && !part.ends_with('.')
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            })
}

pub(super) fn inspect(bytes: &[u8]) -> Result<Song, Problem> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    if archive.len() > 128 || archive.offset() != 0 || archive.has_overlapping_entries()? {
        return Err(Problem::InvalidArchive);
    }
    let mut cover = None;
    let mut descriptor = None;
    let mut files = BTreeMap::new();
    let mut remaining = EXPANDED_LIMIT;
    for index in 0..archive.len() {
        let mut file = archive.by_index(index)?;
        let name = file.name()?.into_owned();
        let size = file.size();
        if !safe(&name)
            || file.is_symlink()
            || file.encrypted()
            || file.name_raw() != name.as_bytes()
        {
            return Err(Problem::InvalidArchive);
        }
        if file.is_dir() && size == 0 {
            continue;
        }
        if !file.is_file() || size == 0 {
            return Err(Problem::InvalidArchive);
        }
        remaining = remaining.checked_sub(size).ok_or(Problem::TooLarge)?;
        // Consume through EOF to verify CRCs. Bound reads independently of
        // the central directory, and retain only the descriptor and headers.
        let mut stream = Read::by_ref(&mut file).take(size + 1);
        if name.ends_with(".dta") && !name.contains('/') {
            if descriptor.is_some() || size > DESCRIPTOR_LIMIT {
                return Err(Problem::InvalidDescriptor);
            }
            let mut body = Vec::new();
            stream
                .read_to_end(&mut body)
                .map_err(|_| Problem::InvalidArchive)?;
            if body.len() as u64 != size {
                return Err(Problem::InvalidArchive);
            }
            descriptor = Some(descriptor::read(&body).ok_or(Problem::InvalidDescriptor)?);
        } else {
            let mut header = [0; 8];
            stream
                .read_exact(&mut header)
                .map_err(|_| Problem::InvalidArchive)?;
            let rest = if name.ends_with("_keep.png_ps3") && size <= COVER_LIMIT {
                let mut pixels = header.to_vec();
                let read = stream
                    .read_to_end(&mut pixels)
                    .map_err(|_| Problem::InvalidArchive)?;
                cover = super::Cover::read(&pixels);
                read as u64
            } else {
                io::copy(&mut stream, &mut io::sink()).map_err(|_| Problem::InvalidArchive)?
            };
            if rest + 8 != size || files.insert(name, (header, size)).is_some() {
                return Err(Problem::InvalidArchive);
            }
        }
    }
    let mut song = descriptor.ok_or(Problem::InvalidDescriptor)?;
    song.cover = cover;
    let key = &song.key;
    song.chart_title_id = chart_title_id(&mut archive, key);
    let mut required = [false; 3];
    for (name, (header, size)) in files {
        let path = name
            .strip_prefix(&format!("{key}/"))
            .ok_or(Problem::InvalidAssets)?;
        let valid = if path == format!("{key}.mid.edat") {
            required[0] = true;
            size > 256 && header.starts_with(b"NPD\0")
        } else if path == format!("gen/{key}.milo_ps3") {
            required[1] = true;
            size > 32 && header.starts_with(&[0xaf, 0xde, 0xbe, 0xcb])
        } else if path == format!("gen/{key}_keep.png_ps3") {
            size > 32 && header.starts_with(&[1, 4, 8])
        } else if path.ends_with(".mogg") && !path.contains('/') {
            let main = path == format!("{key}.mogg");
            required[2] |= main;
            let [version, offset] = header.as_chunks::<4>().0 else {
                return Err(Problem::InvalidAssets);
            };
            (main || path.starts_with("vo_"))
                && (10..=17).contains(&u32::from_le_bytes(*version))
                && (8..size).contains(&u64::from(u32::from_le_bytes(*offset)))
        } else {
            false
        };
        if !valid {
            return Err(Problem::InvalidAssets);
        }
    }
    required
        .iter()
        .all(|present| *present)
        .then_some(song)
        .ok_or(Problem::InvalidAssets)
}
