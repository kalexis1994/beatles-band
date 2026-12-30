//! Desktop dialogs are optional. The command-line import works without a GUI.
use game_setup::DiscMessages;
use std::{
    ffi::OsString,
    io::{self, Write},
    os::unix::ffi::OsStringExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
};

// Minimal Steam and SSH sessions can have a POSIX character set even with
// translated messages. GTK decodes command arguments through LC_CTYPE.
fn zenity() -> Command {
    let mut command = Command::new("zenity");
    if let Some(locale) = std::env::var_os("LC_ALL").filter(|value| !value.is_empty()) {
        command.env_remove("LC_ALL").env("LC_MESSAGES", locale);
    }
    command.env("LC_CTYPE", "C.UTF-8");
    command
}

pub(super) fn messages() -> io::Result<DiscMessages> {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .unwrap_or_default();
    DiscMessages::for_locale(&locale)
}

pub(super) fn show_error(message: &str) {
    if zenity()
        .args([
            "--error",
            "--title=The Beatle Band",
            "--no-markup",
            "--text",
            message,
        ])
        .status()
        .is_err()
    {
        let _ = Command::new("kdialog")
            .args(["--title", "The Beatle Band", "--error", message])
            .status();
    }
}

pub(super) fn choose(labels: &DiscMessages) -> io::Result<Option<PathBuf>> {
    let title = format!("The Beatle Band — {}", labels.title);
    let result = zenity()
        .args([
            "--file-selection",
            "--title",
            &title,
            "--file-filter=*.iso *.ISO *.img *.IMG PARAM.SFO",
        ])
        .output();
    let output = match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Command::new("kdialog")
            .args([
                "--title",
                &title,
                "--getopenfilename",
                ".",
                "*.iso *.ISO *.img *.IMG PARAM.SFO",
            ])
            .output()
            .map_err(|error| {
                io::Error::other(format!(
                    "Install Zenity or KDialog, or use --iso PATH: {error}"
                ))
            })?,
        result => result?,
    };
    if output.status.code() == Some(1) {
        return Ok(None);
    }
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "File selection failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let bytes = output.stdout.strip_suffix(b"\n").unwrap_or(&output.stdout);
    Ok((!bytes.is_empty()).then(|| OsString::from_vec(bytes.to_owned()).into()))
}

pub(super) struct Progress {
    dialog: Option<Child>,
    total: u64,
    copied: u64,
    percent: u64,
}

impl Progress {
    pub(super) fn new(total: u64, edition: &str, labels: Option<&DiscMessages>) -> Self {
        let dialog = labels.and_then(|messages| {
            zenity()
                .args([
                    "--progress",
                    "--title=The Beatle Band",
                    "--auto-close",
                    "--percentage=0",
                    "--text",
                    &format!("{} ({edition})", messages.copying),
                ])
                .stdin(Stdio::piped())
                .spawn()
                .ok()
        });
        Self {
            dialog,
            total,
            copied: 0,
            percent: 0,
        }
    }

    pub(super) fn finish(&mut self) {
        if let Some(input) = self
            .dialog
            .as_mut()
            .and_then(|dialog| dialog.stdin.as_mut())
        {
            let _ = writeln!(input, "100");
        }
    }

    pub(super) fn advance(&mut self, bytes: usize) -> io::Result<()> {
        self.copied += bytes as u64;
        let percent = (100 * self.copied / self.total.max(1)).min(99);
        if self.percent != percent {
            self.percent = percent;
            if let Some(dialog) = &mut self.dialog {
                if let Some(input) = &mut dialog.stdin {
                    writeln!(input, "{percent}").map_err(|_| {
                        io::Error::new(io::ErrorKind::Interrupted, "Disc import cancelled")
                    })?;
                }
            } else if percent.is_multiple_of(10) {
                eprintln!("[setup] {percent}%");
            }
        }
        Ok(())
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        if let Some(child) = &mut self.dialog {
            drop(child.stdin.take());
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translated_arguments_use_utf8_even_without_a_desktop_locale() {
        assert!(zenity().get_envs().any(|(key, value)| {
            key == "LC_CTYPE" && value == Some(std::ffi::OsStr::new("C.UTF-8"))
        }));
    }
}
