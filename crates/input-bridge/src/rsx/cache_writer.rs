//! Bounded background storage for learned renderer resources. Each cache
//! chooses its own queue capacity. Shutdown drains accepted entries.
use std::{
    io,
    sync::mpsc::{self, SyncSender},
    thread::{self, JoinHandle},
};

pub(super) struct CacheWriter<T> {
    sender: Option<SyncSender<T>>,
    worker: Option<JoinHandle<()>>,
}

impl<T: Send + 'static> CacheWriter<T> {
    pub(super) fn start(
        name: &'static str,
        capacity: usize,
        save: impl Fn(&T) -> io::Result<()> + Send + 'static,
    ) -> io::Result<Self> {
        let (sender, receiver) = mpsc::sync_channel(capacity);
        let worker = thread::Builder::new().name(name.into()).spawn(move || {
            for entry in receiver {
                if let Err(error) = save(&entry) {
                    eprintln!("[{name}] Cannot persist cache entry: {error}");
                    break;
                }
            }
        })?;
        Ok(Self {
            sender: Some(sender),
            worker: Some(worker),
        })
    }

    pub(super) fn queue(&self, entry: T) -> bool {
        self.sender
            .as_ref()
            .is_some_and(|sender| sender.try_send(entry).is_ok())
    }
}

impl<T> Drop for CacheWriter<T> {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
