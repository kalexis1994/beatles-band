use super::{Edition, Stage};
use std::{
    fs::File,
    io::{self, Write},
    path::Path,
    process::{Command, Stdio},
};

fn compile_command(argument: &str) -> Command {
    let mut command = Command::new("cmd.exe");
    command.args(["/d", "/c", r"tools\compile_game_module.cmd", argument]);
    let jobs = std::env::var("BAND_BUILD_JOBS")
        .ok()
        .and_then(|text| text.parse::<u32>().ok())
        .unwrap_or(4);
    command.env("BAND_BUILD_JOBS", jobs.clamp(1, 16).to_string());
    command
}

pub fn check_tools() -> io::Result<()> {
    let (_, script) = super::KIT
        .iter()
        .find(|(name, _)| *name == "tools/compile_game_module.cmd")
        .ok_or_else(|| io::Error::other("Missing module compiler"))?;
    let temp = tempfile::tempdir()?;
    std::fs::create_dir(temp.path().join("tools"))?;
    std::fs::write(temp.path().join("tools/compile_game_module.cmd"), script)?;
    let mut command = compile_command("--check");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let status = command
        .current_dir(temp.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if !status.success() {
        return Err(io::Error::other(
            "Required compilation tools are unavailable",
        ));
    }
    Ok(())
}

fn python(tool: &str) -> Command {
    let mut command = Command::new("python.exe");
    command
        .args(["-s", "-X", "utf8"])
        .arg(format!("references/ps3recomp/tools/{tool}.py"));
    command
}

pub(super) fn translate(
    root: &Path,
    edition: Edition,
    archive: &Path,
    log_path: &Path,
    progress: &mut impl FnMut(Stage) -> io::Result<()>,
) -> io::Result<()> {
    let mut log = File::create(log_path)?;
    let mut run = |stage, command: &mut Command| -> io::Result<()> {
        progress(stage)?;
        writeln!(log, "Starting {stage:?}")?;
        command
            .current_dir(root)
            .env("PYTHONUTF8", "1")
            .env_remove("PYTHONPATH")
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log.try_clone()?);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let status = command
            .status()
            .map_err(|e| io::Error::other(format!("{stage:?}: {e}")))?;
        if !status.success() {
            return Err(io::Error::other(format!(
                "{stage:?} failed. See {}",
                log_path.display()
            )));
        }
        Ok(())
    };
    run(
        Stage::Analyze,
        python("ppu_loader").args(["EBOOT.ELF", "-o", "analysis"]),
    )?;
    run(
        Stage::TranslatePpu,
        python("ppu_lifter").args([
            "EBOOT.ELF",
            "--functions",
            "analysis/EBOOT.functions.json",
            "--hle-stubs",
            "analysis/EBOOT.imports.json",
            "--insn-patches",
            "native/multistream_queue.json",
            "--code-end",
            "0xa142f0",
            "--jobs",
            "4",
            "--chunks",
            "64",
            "-o",
            "build/bles00532/ppu",
        ]),
    )?;
    run(
        Stage::TranslateSpu,
        python("build_spu_workloads")
            .args(["--input", "EBOOT.ELF", "--input"])
            .arg(archive)
            .args([
                "--lifted",
                "build/bles00532/spu-fast",
                "--out",
                "build/bles00532/spu-fast/spu_workloads.c",
                "--lifter",
            ])
            .arg(root.join("tools/lift_spu.py")),
    )?;
    run(Stage::Compile, &mut compile_command(edition.title_id()))
}
