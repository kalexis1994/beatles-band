use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const LOG_LIMIT_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug)]
pub enum Outcome {
    Exited(ExitStatus),
    TimeLimit,
    LogLimit,
}

fn monitor(child: &mut Child, directory: &Path, limit: Duration) -> io::Result<Outcome> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Outcome::Exited(status));
        }
        if started.elapsed() >= limit {
            return Ok(Outcome::TimeLimit);
        }
        for name in ["stdout.log", "stderr.log"] {
            if fs::metadata(directory.join(name))?.len() > LOG_LIMIT_BYTES {
                return Ok(Outcome::LogLimit);
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

pub fn run(command: &mut Command, directory: &Path, limit: Duration) -> io::Result<Outcome> {
    fs::create_dir(directory)?;
    let mut child = command
        .current_dir(directory)
        .stdin(Stdio::null())
        .stdout(File::create(directory.join("stdout.log"))?)
        .stderr(File::create(directory.join("stderr.log"))?)
        .spawn()?;
    let result = monitor(&mut child, directory, limit);
    if !matches!(result, Ok(Outcome::Exited(_))) {
        if let Err(error) = child.kill()
            && child.try_wait()?.is_none()
        {
            return Err(error);
        }
        child.wait()?;
    }
    let outcome = result?;
    fs::write(
        directory.join("status.txt"),
        format!("PID {} · {outcome:?}\n", child.id()),
    )?;
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn child_sleeps_only_in_limit_test() {
        if std::env::var_os("BOOT_CHECK_SLEEP_TEST").is_some() {
            std::thread::sleep(Duration::from_secs(10));
        }
    }

    #[test]
    fn stops_only_the_managed_child_and_keeps_its_report() -> io::Result<()> {
        let directory = std::env::temp_dir().join(format!(
            "boot-check-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(io::Error::other)?
                .as_nanos()
        ));
        let mut child = Command::new(std::env::current_exe()?);
        child
            .arg("child_sleeps_only_in_limit_test")
            .env("BOOT_CHECK_SLEEP_TEST", "1");
        let result = run(&mut child, &directory, Duration::from_millis(150))?;
        assert!(matches!(result, Outcome::TimeLimit));
        assert!(fs::read_to_string(directory.join("status.txt"))?.contains("TimeLimit"));
        for name in ["status.txt", "stdout.log", "stderr.log"] {
            fs::remove_file(directory.join(name))?;
        }
        fs::remove_dir(directory)
    }
}
