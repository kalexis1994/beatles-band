//! Inventory by default. Use --levels for an explicit, short live meter session.
use microphone_input::{Preview, Service};
use std::time::{Duration, Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let monitor = match args.next().as_deref() {
        None => false,
        Some("--levels") if args.next().is_none() => true,
        _ => return Err("Usage: microphones [--levels]".into()),
    };
    let service = Service::start()?;
    if monitor {
        service.preview(Preview::All)?;
    }
    let start = Instant::now();
    let mut last = None;
    while start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(200));
        let Some(inventory) = service.latest() else {
            continue;
        };
        if last
            .as_ref()
            .is_none_or(|old| !std::sync::Arc::ptr_eq(old, &inventory))
        {
            println!("Inputs: {}", inventory.inputs.len());
            if let Some(error) = &inventory.error {
                eprintln!("Discovery: {error}");
            }
            for input in &inventory.inputs {
                let source = &input.endpoint;
                println!(
                    "{:016x} {} ({} channels)",
                    source.id.0, source.name, source.channels
                );
                if let Some(error) = &input.error {
                    eprintln!("Capture: {error}");
                }
            }
            last = Some(inventory.clone());
        }
        if monitor {
            for input in &inventory.inputs {
                print!("{:016x}", input.endpoint.id.0);
                for channel in 0..input.endpoint.channels {
                    if let Some(level) = input.level(channel) {
                        print!(
                            " | {:3.0}% rms={:.5} peak={:.5}",
                            level.fill() * 100.0,
                            level.rms,
                            level.peak
                        );
                    } else {
                        print!(" | waiting");
                    }
                }
                println!();
            }
        }
    }
    Ok(())
}
