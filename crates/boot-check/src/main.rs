mod controlled_run;
mod game_layout;

use controlled_run::Outcome;
use game_layout::GameLayout;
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
    let directory = layout.storage.join("runs").join(format!("boot-{run_id}"));
    let mut game = layout.game_command();
    // The mixer loads a module at a different local-store address from its ELF.
    // Let the SDK return to translated instructions after this indirect branch.
    game.env("SPU_INTERP_UNLIFTED", "1");
    println!("Logs: {}", directory.display());
    let outcome = controlled_run::run(&mut game, &directory, Duration::from_secs(seconds))?;
    println!("Result: {outcome:?}");
    Ok(match outcome {
        Outcome::Exited(status) if status.success() => ExitCode::SUCCESS,
        Outcome::TimeLimit => ExitCode::from(124),
        _ => ExitCode::FAILURE,
    })
}
