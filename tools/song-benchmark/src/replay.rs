//! Re-evaluate a single saved trial using the current metrics and end screen contract.
use crate::{Report, playback::Playback, route::Catalog};
use std::io::{self, BufRead};

pub fn read(mut reader: impl BufRead) -> io::Result<Report> {
    let mut bytes = Vec::new();
    let mut playback = Playback::default();
    let mut catalog = Catalog::default();
    let mut row = None;
    let mut playing = false;
    while reader.read_until(b'\n', &mut bytes)? > 0 {
        let text = String::from_utf8_lossy(&bytes);
        let line = text.trim();
        playback.observe_input(line, playing)?;
        if !playing {
            playback.metrics.renderer.observe(line);
        }
        if let Some((_, list)) = line.split_once("[benchmark] list ") {
            row = Some(catalog.observe(list)?);
        } else if let Some(name) = line
            .split_once("[pipeline-trace] song=")
            .map(|(_, symbol)| symbol)
            .or_else(|| {
                // Manual input trials can omit pipeline tracing. The texture loader
                // records the same stage symbol on completion, before gameplay.
                if playing {
                    return None;
                }
                line.strip_prefix("[textures] song=")?
                    .split_once(" prepared=")
                    .map(|(symbol, _)| symbol)
            })
        {
            if !playback.metrics.song.is_empty() && name != playback.metrics.song {
                return Err(io::Error::other("Multiple song symbols in a single trial"));
            }
            playback.metrics.song = name.to_owned();
        } else if let Some((_, screen)) = line.split_once("[benchmark] screen ") {
            if screen == "game_screen" {
                playing = true;
            } else if playing {
                playback.result_screen = screen.into();
                playback.verify_end()?;
            }
        } else if playing && playback.result_screen.is_empty() {
            playback.metrics.sample(line);
        }
        if !playback.result_screen.is_empty() && !playback.pending_input() {
            let row = row
                .filter(|r| !catalog.headers.contains(r))
                .ok_or_else(|| io::Error::other("No selected row"))?;
            playback.metrics.finish();
            return Ok(Report {
                row,
                attempt: String::new(),
                screen: playback.result_screen,
                error: None,
                metrics: playback.metrics,
            });
        }
        bytes.clear();
    }
    Err(io::Error::other("Truncated trial"))
}

#[cfg(test)]
mod tests {
    use super::*;
    const TRIAL: &str = "[benchmark] list 54 55 48 9 48,55,56\n[pipeline-trace] song=test_track\n[benchmark] screen game_screen\n[band-frame] 42 18 140 5 0 0 0 0 9 2 1 2 0 3000\n[rhythm] mix_ms=32000 note_ms=28000\n[benchmark] screen ";
    #[test]
    fn grouped_drums_require_the_summary_on_either_side_of_results() -> io::Result<()> {
        let start =
            "[benchmark] drum-coverage-start\n[benchmark] drum-fx ms=10 energy=0.0 active=false\n";
        let end = "[benchmark] drum-coverage groups=10 chords=4 triples=2 fast_runs=1 longest=6 switches=4 close_switches=2 mismatched_polls=0 observed_hits=15 observed_misses=1\n";
        let log = TRIAL.replace("[rhythm]", &format!("{start}[rhythm]"));
        let results = format!("{log}coop_endgame_screen\n");
        assert!(read(results.as_bytes()).is_err());
        for record in [
            format!("{results}{end}"),
            results.replace(
                "[benchmark] screen coop",
                &format!("{end}[benchmark] screen coop"),
            ),
        ] {
            let parsed = read(record.as_bytes())?;
            let sample = parsed
                .metrics
                .drums
                .and_then(|d| d.coverage)
                .ok_or_else(|| io::Error::other("Missing coverage"))?;
            assert_eq!((sample.triples, sample.observed_misses), (2, 1));
            assert!(read(record.replace("triples=2", "triples=5").as_bytes()).is_err());
        }
        Ok(())
    }

    #[test]
    fn counts_drum_input_only_in_completed_gameplay() -> io::Result<()> {
        let events = concat!(
            "[benchmark] drum-strike surface=Kick channel=10 velocity=96 age_us=5\n",
            "[benchmark] drum-strike surface=RedPad channel=10 velocity=96 age_us=5\n",
            "[benchmark] drum-strike surface=GreenTom channel=10 velocity=96 age_us=5\n",
            "[benchmark] drum-strike surface=YellowCymbal channel=10 velocity=96 age_us=5\n",
            "[benchmark] drum-fx ms=25000 energy=1.000 active=false phrase=0 surfaces=3\n"
        );
        let log = format!(
            "{events}{}",
            TRIAL.replace("[rhythm]", &format!("{events}[rhythm]"))
        );
        assert!(read(log.as_bytes()).is_err());
        let complete = format!("{log}coop_endgame_screen\n{events}");
        let drums = read(complete.as_bytes())?
            .metrics
            .drums
            .ok_or_else(|| io::Error::other("Missing drum input"))?;
        assert_eq!(drums.strikes.kick, 1);
        assert_eq!(drums.strikes.red_pad, 1);
        assert_eq!(drums.strikes.toms, 1);
        assert_eq!(drums.strikes.cymbals, 1);
        assert_eq!(drums.meter.map(|meter| meter.deployments), Some(0));
        assert_eq!(drums.invalid_samples, 0);
        let ordinary = read(format!("{TRIAL}coop_endgame_screen\n").as_bytes())?;
        assert!(ordinary.metrics.drums.is_none());
        Ok(())
    }

    #[test]
    fn captures_the_effective_vulkan_limit_without_assuming_a_default() -> io::Result<()> {
        for (limit, expected) in [
            ("0", None),
            ("bad", None),
            ("512", Some(512)),
            ("1024", Some(1024)),
        ] {
            let trial = format!(
                "[RSX vulkan] draw batching: on (up to {limit} draws per submission)\n{TRIAL}coop_endgame_screen\n"
            );
            assert_eq!(
                read(trial.as_bytes())?.metrics.renderer.vulkan_batch_limit,
                expected
            );
        }
        Ok(())
    }

    #[test]
    fn distinguishes_a_cold_cache_from_no_vulkan_telemetry() -> io::Result<()> {
        for (line, count) in [
            (
                "[vk-recipes] Prepared 0 pipelines from 0 recipes in 4 ms",
                Some(0),
            ),
            (
                "[vk-recipes] Prepared 3 pipelines from 4 recipes in 12 ms",
                Some(3),
            ),
            (
                "[vk-recipes] Prepared 4 pipelines from 3 recipes in 12 ms",
                None,
            ),
            ("[vk-recipes] Prepared", None),
        ] {
            let trial = format!("{line}\n{TRIAL}coop_endgame_screen\n");
            assert_eq!(
                read(trial.as_bytes())?.metrics.renderer.vulkan_prepared,
                count
            );
        }
        Ok(())
    }

    #[test]
    fn records_warmup_order_without_confusing_completion_with_smooth_playback() -> io::Result<()> {
        let boot = "[motion] supported=0 native=1920x1080\n[pipelines] startup provider=0 hdr=1\n[pipelines] driver_hits=0 created=2277 shader_compiles=2\n[display] output=1920x1080 fullscreen=1 hdr=1 vsync=1 applied=1\n";
        let song = format!(
            "{}coop_endgame_screen\n",
            TRIAL.replace("42 18", "42 91.32")
        );
        let m = read(format!("{boot}{song}").as_bytes())?.metrics;
        assert_eq!(m.over_50_ms, 1);
        assert_eq!(m.renderer.probed_before_warmup, Some(true));
        assert_eq!(m.renderer.warmup_provider, Some(0));
        assert_eq!(m.renderer.active_provider, Some(0));
        assert_eq!(m.renderer.active_hdr, Some(true));
        assert_eq!(m.renderer.created, Some(2277));
        let late = "[pipelines] driver_hits=0 created=2277\n[motion] supported=0\n";
        let old = read(format!("{late}{song}").as_bytes())?.metrics;
        assert_eq!(old.renderer.probed_before_warmup, Some(false));
        assert_eq!(old.renderer.warmup_provider, None);
        Ok(())
    }

    #[test]
    fn usb_trials_require_the_same_profiled_joystick_and_correct_colors() -> io::Result<()> {
        let start = "[guitar] id=3 profile=five-fret:ff00d0ffedfe00002255000000007606\n";
        let trial = TRIAL.replace("[benchmark] screen game_screen\n",
            "[benchmark] screen game_screen\n[benchmark] guitar-usb id=3\n[benchmark] guitar-strums sent=1 received=1\n");
        let end = "[benchmark] guitar-end model=GenericUSB sent=12 received=12 errors=0\n";
        let log = format!("{start}{trial}coop_endgame_screen\n{end}");
        assert_eq!(
            read(log.as_bytes())?
                .metrics
                .guitar
                .map(|trial| trial.received),
            Some(12)
        );
        let calibration = "[benchmark] guitar-whammy layout=connect-reverse levels=5/5\n";
        let calibrated = log.replace(end, &format!("{calibration}{end}"));
        let usb = read(calibrated.as_bytes())?
            .metrics
            .guitar
            .and_then(|trial| trial.usb);
        assert!(
            usb.is_some_and(|sweep| sweep.layout == "connect-reverse" && sweep.whammy_levels == 5)
        );
        let textures = "[textures] song=test_track prepared=0 shared=0 upload_bytes=0";
        let manual = log.replace("[pipeline-trace] song=test_track", textures);
        assert_eq!(read(manual.as_bytes())?.metrics.song, "test_track");
        for invalid in [
            calibrated.replace("5/5", "4/5"),
            calibrated.replace(calibration, &calibration.repeat(2)),
            log.replace(start, ""),
            format!("[textures] song=another_track prepared=1\n{log}"),
            log.replace("usb id=3", "usb id=4"),
            log.replace("errors=0", "errors=1"),
            log.replace("received=12", "received=11"),
            log.replace(end, ""),
        ] {
            assert!(read(invalid.as_bytes()).is_err());
        }
        Ok(())
    }

    #[test]
    fn require_matching_virtual_receiver_counters_on_either_side_of_results() -> io::Result<()> {
        let trial = format!("[guitar] virtual port=1 model=Live\n{TRIAL}")
            .replace(
                "[benchmark] screen game_screen\n",
                "[benchmark] screen game_screen\n[benchmark] guitar-strums sent=1 received=1\n",
            )
            .trim_end_matches("[benchmark] screen ")
            .to_owned();
        let end = "[benchmark] guitar-end model=Live sent=155 received=155\n";
        let screen = "[benchmark] screen coop_endgame_screen\n";
        for log in [
            format!("{trial}{screen}{end}"),
            format!("{trial}{end}{screen}"),
        ] {
            let summary = read(log.as_bytes())?
                .metrics
                .guitar
                .ok_or_else(|| io::Error::other("Missing strums"))?;
            assert_eq!(summary.model, "Live");
            assert_eq!(summary.received, 155);
            for invalid in [
                log.replace(end, ""),
                log.replace("received=155", "received=154"),
                log.replace("guitar-end model=Live", "guitar-end model=Mustang"),
                log.replace(screen, ""),
            ] {
                assert!(read(invalid.as_bytes()).is_err());
            }
        }
        Ok(())
    }

    #[test]
    fn only_a_verified_quickplay_result_completes_the_trial() -> io::Result<()> {
        let finished = format!("{TRIAL}coop_endgame_screen\n");
        let report = read(finished.as_bytes())?;
        assert_eq!(report.row, 54);
        assert_eq!(report.metrics.frames, 1);
        for other in [
            "fail_screen",
            "pause_screen",
            "score_options",
            "win_popup",
            "",
        ] {
            assert!(read(format!("{TRIAL}{other}").as_bytes()).is_err());
        }
        assert!(read(finished.replace("28000", "1").as_bytes()).is_err());
        assert!(read(finished.replace("test_track", "").as_bytes()).is_err());
        Ok(())
    }
}
