//! Only owned snapshots cross the file dialog and I/O thread boundary.
use super::dialog::Status;
use song_library::{Candidate, Entry, Outcome, Problem};
use std::sync::Arc;
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
};

pub(super) struct Preview {
    candidate: Candidate,
    library: PathBuf,
}

pub(super) enum ResultPage {
    Cancel,
    Catalog(Arc<[Entry]>),
    Review(Preview),
    Notice(Status),
}

impl Preview {
    pub fn song(&self) -> &song_library::Song {
        self.candidate.song()
    }

    pub fn load(path: &Path, library: PathBuf) -> Result<ResultPage, Problem> {
        let candidate = Candidate::open(path)?;
        if candidate.exists(&library)? {
            return Ok(ResultPage::Notice(Status::Duplicate));
        }
        Ok(ResultPage::Review(Self { candidate, library }))
    }

    pub fn add(self) -> Result<ResultPage, Problem> {
        match self.candidate.add_to(&self.library)? {
            Outcome::Duplicate => Ok(ResultPage::Notice(Status::Duplicate)),
            Outcome::Added => catalog(),
        }
    }
}

pub(super) fn choose(title: String) -> Result<ResultPage, Problem> {
    let Some(path) = rfd::FileDialog::new()
        .set_title(title)
        .add_filter("ZIP", &["zip"])
        .pick_file()
    else {
        return Ok(ResultPage::Cancel);
    };
    Preview::load(&path, directory())
}

fn directory() -> PathBuf {
    std::env::var_os("BAND_CONTROLS_FILE")
        .map(|p| PathBuf::from(p).with_file_name("songs"))
        .unwrap_or_else(|| PathBuf::from("songs"))
}

pub(super) fn catalog() -> Result<ResultPage, Problem> {
    super::super::instrument_font::prepare();
    Ok(ResultPage::Catalog(
        song_library::list(&directory())?.into(),
    ))
}

pub(super) fn remove(entry: &Entry) -> Result<ResultPage, Problem> {
    entry.remove_from(&directory())?;
    catalog()
}

pub(super) fn start(
    job: impl FnOnce() -> Result<ResultPage, Problem> + Send + 'static,
) -> mpsc::Receiver<ResultPage> {
    let (send, receive) = mpsc::channel();
    if let Err(error) = thread::Builder::new()
        .name("song-library".into())
        .spawn(move || {
            let page = job().unwrap_or_else(|error| {
                eprintln!("[songs] Import failed: {error:?}");
                ResultPage::Notice(match error {
                    Problem::InvalidArchive => Status::Archive,
                    Problem::InvalidDescriptor => Status::Descriptor,
                    Problem::InvalidAssets => Status::Assets,
                    Problem::TooLarge => Status::TooLarge,
                    Problem::Storage(_) => Status::Storage,
                })
            });
            let _ = send.send(page);
        })
    {
        eprintln!("[songs] Cannot start import: {error}");
    }
    receive
}
