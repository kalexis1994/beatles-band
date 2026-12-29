mod controlled_run;

use boot_check::GameLayout;
use controlled_run::Outcome;
use std::error::Error;
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let seconds = args
        .next()
        .map(|value| value.parse::<u64>())
        .transpose()?
        .unwrap_or(75);
    if !(1..=300).contains(&seconds) || args.next().is_some() {
        return Err("Usage: boot-check [seconds: 1..300]".into());
    }
    let layout = GameLayout::prepare(&std::env::current_dir()?)?;
    let run_id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let directory = layout
        .storage
        .join("Cache/runs")
        .join(format!("boot-{run_id}"));
    let mut game = layout.game_command();
    // Diagnostics must never publish an autosave into the player's profile.
    game.env("PS3_GAMEDATA_ROOT", directory.join("gamedata"));
    println!("Logs: {}", directory.display());
    let outcome = controlled_run::run(&mut game, &directory, Duration::from_secs(seconds))?;
    println!("Result: {outcome:?}");
    Ok(match outcome {
        Outcome::Exited(status) if status.success() => ExitCode::SUCCESS,
        Outcome::TimeLimit => ExitCode::from(124),
        _ => ExitCode::FAILURE,
    })
}
