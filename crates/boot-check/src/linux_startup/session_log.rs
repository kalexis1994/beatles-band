//! Keep filesystem writeback out of the frame clock and the SDK's stdio
//! locks. Steam tracks the original launcher PID, which execs the game.
use std::io::{self, Read, Write};

pub const WRITER_ARGUMENT: &str = "--relay-session-log";

/// A single local stream preserves the order of writes from both channels.
/// The kernel bounds the queue. The writer sees EOF when the game closes
/// both handles, including when the launcher fails to exec the game.
#[cfg(target_os = "linux")]
pub(super) fn attach(
    game: &mut std::process::Command,
    launcher: &std::path::Path,
    log: &std::fs::File,
) -> io::Result<()> {
    use std::os::{fd::OwnedFd, unix::net::UnixStream};
    use std::process::Command;

    let (producer, consumer) = UnixStream::pair()?;
    let errors = producer.try_clone()?;
    // The writer must outlive exec. It exits on EOF and cannot inherit a
    // producer endpoint because both descriptors are close-on-exec.
    let _writer = Command::new(launcher)
        .arg(WRITER_ARGUMENT)
        .stdin(OwnedFd::from(consumer))
        .stdout(log.try_clone()?)
        .spawn()?;
    game.stdout(OwnedFd::from(producer))
        .stderr(OwnedFd::from(errors));
    Ok(())
}

/// Continue consuming after a disk error. Closing the stream early could
/// otherwise turn the next diagnostic into a broken pipe in the game.
pub fn forward(mut input: impl Read, mut output: impl Write) -> io::Result<()> {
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
    fn forwards_complete_binary_stream_and_unterminated_tail() -> io::Result<()> {
        let bytes = (0..=255).cycle().take(131_077).collect::<Vec<u8>>();
        let mut log = Vec::new();
        forward(&bytes[..], &mut log)?;
        assert_eq!(log, bytes);
        Ok(())
    }

    #[test]
    fn drains_the_game_stream_when_storage_fills() {
        let bytes = vec![1; 256 * 1024];
        let mut input = &bytes[..];
        let mut full = [0; 16];
        assert!(forward(&mut input, &mut full[..]).is_err());
        assert!(input.is_empty());
    }
}
