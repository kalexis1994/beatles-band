//! One renderer session owns all prepared COM references. Only copied BC
//! blocks can cross the thread boundary to the storage worker.
use super::{Batch, Key, MIN_BURST, Prepared, storage};
use crate::{performance::Stage, rsx::song_preload::Stream};
use std::{
    collections::HashSet,
    ffi::c_void,
    path::Path,
    ptr::{self, NonNull},
    time::Instant,
};

type Upload = extern "C" fn(&Key, *const u8, usize, usize) -> *mut c_void;
type Release = extern "C" fn(NonNull<c_void>);

/// # Safety
/// The live renderer lends the full readable span for the duration of
/// the call. The span can include row padding, mip levels and partial words.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_texture_fingerprint(source: *const u8, bytes: u32) -> u64 {
    if source.is_null() || bytes == 0 || bytes as usize > isize::MAX as usize {
        return 0;
    }
    // SAFETY: the adapter validated the entire mapping before this call.
    super::content_hash(unsafe { std::slice::from_raw_parts(source, bytes as usize) })
}

struct Texture {
    handle: NonNull<c_void>,
    release: Release,
}

impl Drop for Texture {
    fn drop(&mut self) {
        (self.release)(self.handle);
    }
}

pub(in crate::rsx) struct Session {
    prepared: Prepared<Texture>,
    selected: Prepared<Texture>,
    shared: HashSet<Key>,
    stream: Stream<(Key, Vec<u8>)>,
    upload: Upload,
    release: Release,
    writer: storage::Writer,
    batch: Batch,
    frame_hits: usize,
}

impl Session {
    fn submit(&mut self) -> bool {
        self.writer
            .queue((self.stream.song, std::mem::take(&mut self.batch)))
    }

    pub(in crate::rsx) fn advance(&mut self, stage: Stage) {
        if self.stream.song != stage.song() && self.stream.song.is_some() && self.batch.bytes != 0 {
            self.submit();
        }
        if self.stream.select(stage, |path, sender| {
            if let Some(batch) = storage::song_batch(path) {
                for image in batch.images {
                    if sender.send(image).is_err() {
                        break;
                    }
                }
            }
        }) {
            self.selected = Prepared::new();
            self.shared.clear();
        }
        let initial_bytes = self.selected.upload_bytes;
        let done = self.stream.drain(|(key, source)| {
            if self.prepared.find(&key, &source).is_some() {
                // This exact image is already resident in the startup set.
                self.shared.insert(key);
            } else {
                self.selected.insert(key, source, |key, bytes, padded| {
                    let handle =
                        NonNull::new((self.upload)(key, bytes.as_ptr(), bytes.len(), padded))?;
                    Some(Texture {
                        handle,
                        release: self.release,
                    })
                });
            }
            self.selected.upload_bytes - initial_bytes < 2 * 1024 * 1024
        });
        if done && let Some(song) = self.stream.song {
            eprintln!(
                "[textures] song={} prepared={} shared={} upload_bytes={}",
                song.name(),
                self.selected.images.len(),
                self.shared.len(),
                self.selected.upload_bytes
            );
        }
    }
}

/// Upload copies the source before returning an owned reference. Both
/// callbacks remain valid until the renderer closes its session.
#[unsafe(no_mangle)]
pub extern "C" fn band_prepare_textures(upload: Upload, release: Release) -> *mut Session {
    if std::env::var_os("BAND_NO_TEXTURE_PRELOAD").is_some() {
        return ptr::null_mut();
    }
    open_session(Path::new("scratch/band-textures-v1"), upload, release)
}

fn open_session(directory: &Path, upload: Upload, release: Release) -> *mut Session {
    let start = Instant::now();
    let writer = match storage::start_writer(directory.to_owned()) {
        Ok(writer) => writer,
        Err(error) => {
            eprintln!("[textures] Cannot start cache worker: {error}");
            return ptr::null_mut();
        }
    };
    let mut prepared = Prepared::new();
    let mut failed = 0;
    storage::visit(directory, |key, source| {
        prepared.insert(key, source, |key, bytes, upload_bytes| {
            let handle = NonNull::new(upload(key, bytes.as_ptr(), bytes.len(), upload_bytes));
            if handle.is_none() {
                failed += 1;
            }
            handle.map(|handle| Texture { handle, release })
        });
    });
    eprintln!(
        "[textures] ready={} upload_bytes={} failed={failed} startup_ms={}",
        prepared.images.len(),
        prepared.upload_bytes,
        start.elapsed().as_millis()
    );
    Box::into_raw(Box::new(Session {
        prepared,
        selected: Prepared::new(),
        shared: HashSet::new(),
        stream: Stream::new(directory, "song-materials"),
        upload,
        release,
        writer,
        batch: Batch::default(),
        frame_hits: 0,
    }))
}

/// # Safety
/// The renderer lends a readable source for the call and must AddRef a hit
/// before transferring it to the live cache. No guest pointer is retained.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_find_texture(
    session: &mut Session,
    key: &Key,
    source: *const u8,
    length: usize,
) -> *mut c_void {
    if source.is_null()
        || key
            .layout()
            .is_none_or(|layout| layout.source_bytes != length)
    {
        return ptr::null_mut();
    }
    // SAFETY: the SDK has resolved this exact guest span for the current draw.
    let bytes = unsafe { std::slice::from_raw_parts(source, length) };
    if let Some(texture) = session.selected.find(key, bytes) {
        session.frame_hits += 1;
        return texture.handle.as_ptr();
    }
    if let Some(texture) = session.prepared.find(key, bytes) {
        if session.stream.song.is_some() && !session.shared.contains(key) {
            session.batch.record(*key, bytes);
        }
        session.frame_hits += 1;
        return texture.handle.as_ptr();
    }
    ptr::null_mut()
}

/// # Safety
/// After a successful live upload the SDK lends the same readable span
/// for the duration of this call. Only an owned copy can reach the worker.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_record_texture(
    session: &mut Session,
    key: &Key,
    source: *const u8,
    length: usize,
) {
    if !source.is_null()
        && key
            .layout()
            .is_some_and(|layout| layout.source_bytes == length)
    {
        // SAFETY: the SDK has resolved this exact span for the material.
        session
            .batch
            .record(*key, unsafe { std::slice::from_raw_parts(source, length) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn band_finish_texture_frame(session: &mut Session, frame: u32) {
    let hits = std::mem::take(&mut session.frame_hits);
    let count = session.batch.images.len();
    if count >= MIN_BURST
        || (session.stream.song.is_some() && count > 0 && frame.is_multiple_of(60))
    {
        let queued = session.submit();
        eprintln!("[textures] frame={frame} burst={count} queued={queued} reused={hits}");
    } else {
        if session.stream.song.is_none() {
            session.batch.images.clear();
            session.batch.bytes = 0;
        }
        if hits != 0 {
            eprintln!("[textures] frame={frame} reused={hits}");
        }
    }
}

/// # Safety
/// Called once after the last GPU fence, before releasing the device.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_close_textures(session: *mut Session) {
    if !session.is_null() {
        // SAFETY: this is the unique pointer returned by open_session.
        let mut session = unsafe { Box::from_raw(session) };
        if session.stream.song.is_some() && session.batch.bytes != 0 {
            session.submit();
        }
    }
}

#[cfg(test)]
mod tests;
