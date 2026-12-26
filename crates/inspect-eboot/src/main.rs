mod executable_report;

use ps3_executable::read_executable_header;
use std::error::Error;
use std::io::{self, Read};
use std::process::ExitCode;

const MAX_INPUT_BYTES: u64 = 64 * 1024 * 1024;

fn inspect_stdin() -> Result<(), Box<dyn Error>> {
    let mut executable = Vec::new();
    io::stdin()
        .lock()
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut executable)?;
    if executable.len() as u64 > MAX_INPUT_BYTES {
        return Err("SELF input exceeds 64 MiB".into());
    }
    let header = read_executable_header(&executable)?;
    let report = executable_report::to_json(&header);
    serde_json::to_writer(io::stdout().lock(), &report)?;
    Ok(())
}

fn main() -> ExitCode {
    if std::env::args_os().len() != 1 {
        eprintln!("Usage: inspect-eboot < EBOOT.BIN");
        return ExitCode::FAILURE;
    }
    match inspect_stdin() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("inspect-eboot: {error}");
            ExitCode::FAILURE
        }
    }
}
