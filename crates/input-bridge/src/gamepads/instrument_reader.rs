//! The registry owns each worker. Only the decoder is shared with the pad thread.
//! Joining on drop guarantees an old device cannot write to a reused port.
use std::{
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
};

pub(super) struct Reader<T> {
    state: Arc<Mutex<T>>,
    stop: mpsc::Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl<T: Send + 'static> Reader<T> {
    pub(super) fn spawn(
        name: &str,
        player: T,
        listen: impl FnOnce(&Mutex<T>, mpsc::Receiver<()>) + Send + 'static,
    ) -> Option<Self> {
        let state = Arc::new(Mutex::new(player));
        let shared = state.clone();
        let (stop, quit) = mpsc::channel();
        let worker = thread::Builder::new()
            .name(name.into())
            .spawn(move || listen(&shared, quit))
            .ok()?;
        Some(Self {
            state,
            stop,
            worker: Some(worker),
        })
    }
    pub(super) fn connected(&self) -> bool {
        self.worker
            .as_ref()
            .is_some_and(|thread| !thread.is_finished())
    }
    pub(super) fn with_state<R>(&self, read: impl FnOnce(&mut T) -> R) -> Option<R> {
        if !self.connected() {
            return None;
        }
        let mut player = self.state.lock().ok()?;
        Some(read(&mut player))
    }
}

impl<T> Drop for Reader<T> {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}
