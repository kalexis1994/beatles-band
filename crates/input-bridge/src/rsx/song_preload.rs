//! A settled Quickplay selection owns one stream per resource type. Replacing
//! the receiver disconnects the previous reader, even on a rapid A/B/A switch.
//! Only owned CPU resources cross the channel. GPU creation stays on Live Draw.
use super::{pipeline_cache, texture_preload};
use crate::performance::{Song, Stage};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread,
    time::{Duration, Instant},
};

pub(super) fn directory(root: &Path, song: Song) -> PathBuf {
    root.join("songs").join(format!("song-{}", song.name()))
}

pub(super) struct Stream<T> {
    root: PathBuf,
    pub song: Option<Song>,
    receiver: Option<Receiver<T>>,
    kind: &'static str,
}

impl<T: Send + 'static> Stream<T> {
    pub fn new(root: &Path, kind: &'static str) -> Self {
        Self {
            root: root.to_owned(),
            song: None,
            receiver: None,
            kind,
        }
    }

    /// Returns true when the caller must retire the previous song's handles.
    pub fn select(&mut self, stage: Stage, read: fn(&Path, SyncSender<T>)) -> bool {
        let next = stage.song();
        if !matches!(stage, Stage::Selected(_) | Stage::Loading(_)) {
            self.receiver = None;
        }
        if self.song == next {
            return false;
        }
        self.song = next;
        self.receiver = None;
        if let Stage::Selected(song) | Stage::Loading(song) = stage {
            let path = directory(&self.root, song);
            let (sender, receiver) = mpsc::sync_channel(16);
            match thread::Builder::new()
                .name(self.kind.into())
                .spawn(move || {
                    if path.is_dir() {
                        read(&path, sender);
                    }
                }) {
                Ok(_) => self.receiver = Some(receiver),
                Err(error) => eprintln!("[{}] Cannot start song reader: {error}", self.kind),
            }
        }
        true
    }

    /// Never wait for disk. A single driver call cannot be preempted.
    pub fn drain(&mut self, mut prepare: impl FnMut(T) -> bool) -> bool {
        let Some(receiver) = self.receiver.as_ref() else {
            return false;
        };
        let start = Instant::now();
        for _ in 0..16 {
            match receiver.try_recv() {
                Ok(item) => {
                    if !prepare(item) || start.elapsed() >= Duration::from_millis(2) {
                        break;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.receiver = None;
                    return true;
                }
            }
        }
        false
    }
}

/// Called only after the completed presentation fence. Both sessions belong
/// exclusively to the renderer. Release the input lock before any driver call.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_prepare_song_frame(
    pipelines: Option<&mut pipeline_cache::Session>,
    textures: Option<&mut texture_preload::Session>,
) {
    let Ok(input) = crate::INPUT.try_lock() else {
        return;
    };
    let stage = input.stage;
    let has_imports = input
        .quickplay_songs
        .values()
        .any(|status| *status == song_library::quickplay::Availability::Published);
    drop(input);
    if let Some(session) = pipelines {
        session.advance(stage, has_imports);
    }
    if let Some(session) = textures {
        session.advance(stage);
    }
}

#[cfg(test)]
mod tests;
