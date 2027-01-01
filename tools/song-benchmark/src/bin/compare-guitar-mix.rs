//! Offline comparison of isolated Quickplay runs. Never emit samples.
#[path = "guitar_mix/capture.rs"]
mod capture;
#[path = "guitar_mix/signal.rs"]
mod signal;
#[path = "guitar_mix/verification.rs"]
mod verification;
use capture::Capture;
use signal::{Difference, compare};
use std::{env, io, path::PathBuf};

fn median(blocks: &[Difference], measure: impl Fn(&Difference) -> f64) -> f64 {
    let mut values: Vec<_> = blocks.iter().map(measure).collect();
    values.sort_by(f64::total_cmp);
    (values[values.len() / 2] + values[(values.len() - 1) / 2]) * 0.5
}

fn summarize(blocks: &[Difference]) -> String {
    let count = blocks.len();
    if count == 0 {
        return "no usable signal".into();
    }
    let mut offsets: Vec<_> = blocks.iter().map(|b| b.offset_frames).collect();
    offsets.sort_unstable();
    let spread = offsets[count - 1] - offsets[0];
    format!(
        "n={count} rms={:.1} residual={:.1} delta={:+.2} tone={:.2} corr={:.4} lag_span={spread}",
        median(blocks, |b| b.reference_db),
        median(blocks, |b| b.residual_db),
        median(blocks, |b| b.level_delta_db),
        median(blocks, |b| b.tone_delta_db),
        median(blocks, |b| b.correlation)
    )
}

fn main() -> io::Result<()> {
    let paths: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    let [reference, candidate] = paths.as_slice() else {
        return Err(io::Error::other(
            "Usage: compare-guitar-mix REFERENCE_DIR CANDIDATE_DIR",
        ));
    };
    let reference = Capture::read(reference)?;
    let candidate = Capture::read(candidate)?;
    if reference.evidence.validate()? != candidate.evidence.validate()? {
        return Err(io::Error::other("Different audio tracks"));
    }
    if reference.song != candidate.song {
        return Err(io::Error::other("Different songs"));
    }
    println!(
        "Native guitar FX | reference: {} | candidate: {}",
        reference.evidence.bank_status(),
        candidate.evidence.bank_status()
    );
    println!(
        "{} | origin in frames {} / {}",
        reference.song, reference.origin, candidate.origin
    );
    for (window, start_ms) in [
        4000, 5000, 6000, 7000, 8000, 12000, 13500, 15000, 16500, 18000,
    ]
    .into_iter()
    .enumerate()
    {
        let width = if start_ms < 9000 { 1000 } else { 1500 };
        let blocks: Vec<_> = (start_ms + 300..start_ms + width - 200)
            .step_by(100)
            .filter_map(|time| {
                let index = Capture::frame_at(time);
                compare(&reference.frames, &candidate.frames, index, index)
            })
            .collect();
        let position = (window % 5) as u8;
        let switch = |take: &Capture| {
            take.evidence
                .switch(
                    (start_ms + 300) as u32,
                    (start_ms + width - 200) as u32,
                    position,
                )
                .ok_or_else(|| {
                    io::Error::other(format!("Unexpected preset or activation at {start_ms} ms"))
                })
        };
        println!(
            "{start_ms:5} switch={}/{} {}",
            switch(&reference)?,
            switch(&candidate)?,
            summarize(&blocks)
        );
    }
    Ok(())
}
