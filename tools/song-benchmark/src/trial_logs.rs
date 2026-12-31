//! Match the Linux launcher's bounded stream handoff, keeping the two
//! channels separate because only stderr drives the benchmark route.
use std::{
    fs::File,
    io::{self, Read, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    path::Path,
    process::Command,
    thread::{self, JoinHandle},
};

pub(crate) struct TrialLogs(Vec<JoinHandle<io::Result<()>>>);

impl TrialLogs {
    pub(crate) fn attach(game: &mut Command, root: &Path) -> io::Result<Self> {
        let mut logs = Self(Vec::with_capacity(2));
        game.stdout(logs.channel(&root.join("stdout.log"))?);
        game.stderr(logs.channel(&root.join("stderr.log"))?);
        Ok(logs)
    }

    fn channel(&mut self, path: &Path) -> io::Result<OwnedFd> {
        let output = File::create(path)?;
        let (sender, receiver) = UnixStream::pair()?;
        let writer = thread::Builder::new()
            .name("trial-log".into())
            .spawn(move || forward(receiver, output))?;
        self.0.push(writer);
        Ok(sender.into())
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Call only after the game has closed both writers. Join both readers
    /// even when one log could not be saved.
    pub(crate) fn drain(&mut self) -> io::Result<()> {
        let mut result = Ok(());
        for worker in self.0.drain(..) {
            let status = worker
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("Trial log writer panicked")));
            result = result.and(status);
        }
        result
    }
}

fn forward(mut input: impl Read, mut output: impl Write) -> io::Result<()> {
    // Route selection reads the growing file. Do not wait for a full buffer
    // to publish the last line of a menu that is waiting for input.
    if let Err(error) = io::copy(&mut input, &mut output) {
        let _ = io::copy(&mut input, &mut io::sink());
        return Err(error);
    }
    output.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_channels_separate_and_drains_after_exit() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("trial-logs-{}", std::process::id()));
        std::fs::create_dir(&root)?;
        let mut game = Command::new("sh");
        let mut logs = TrialLogs::attach(&mut game, &root)?;
        let mut child = game.args(["-c", "printf out; printf err >&2"]).spawn()?;
        drop(game);
        assert!(child.wait()?.success());
        logs.drain()?;
        assert!(logs.is_empty());
        assert_eq!(std::fs::read(root.join("stderr.log"))?, b"err");
        assert_eq!(std::fs::read(root.join("stdout.log"))?, b"out");
        std::fs::remove_dir_all(root)
    }

    #[test]
    fn failed_writes_do_not_disconnect_the_producer() {
        let bytes = [7; 32768];
        let mut source = &bytes[..];
        assert!(forward(&mut source, &mut [0; 8][..]).is_err());
        assert!(source.is_empty());
    }
}
