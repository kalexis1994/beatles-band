#![allow(clippy::unwrap_used)]
use song_library::{Candidate, Outcome, Problem};
use std::{
    fs,
    io::{Cursor, Write},
};
use zip::{ZipWriter, write::SimpleFileOptions};

const DTA: &str = r#"(demo
    (name "A & B (Live)") ; (song_id 0)
    (context {do (song_id 99)})
    (song_id 47) (game_origin beatles)
    (song (name songs/demo/demo) (tracks ((guitar (0 1)))) (vocal_parts 2))
    (rank (guitar 321) (bass 0)) (preview 15000 30000)
    (album_name "Test") (date_released "1965-10-01"))"#;

fn archive(dta: &str, extra: Option<&str>, omit: Option<&str>) -> Vec<u8> {
    let mut header = b"NPD\0".to_vec();
    header.resize(16, 0);
    header.extend_from_slice(b"UP0000-BLUS12345_00-EXAMPLE");
    archive_with_chart(dta, extra, omit, &header)
}

fn archive_with_chart(
    dta: &str,
    extra: Option<&str>,
    omit: Option<&str>,
    header: &[u8],
) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let mut file = |path: &str, header: &[u8]| {
        if omit == Some(path) {
            return;
        }
        writer
            .start_file(path, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(header).unwrap();
        if !path.ends_with(".dta") {
            writer.write_all(&[0; 300]).unwrap()
        }
    };
    file("demoV2.dta", dta.as_bytes());
    file("demo/demo.mid.edat", header);
    file("demo/demo.mogg", &[13, 0, 0, 0, 32, 0, 0, 0]);
    file("demo/gen/demo.milo_ps3", &[0xaf, 0xde, 0xbe, 0xcb]);
    file("demo/gen/demo_keep.png_ps3", &[1, 4, 8]);
    if let Some(path) = extra {
        file(path, dta.as_bytes())
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn preview_does_not_write_and_commit_uses_reviewed_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let library = dir.path().join("songs");
    let path = dir.path().join("renamed.zip");
    let bytes = archive(DTA, None, None);
    fs::write(&path, &bytes).unwrap();
    let candidate = Candidate::open(&path).unwrap();
    assert_eq!(candidate.song().title, "A & B (Live)");
    assert_eq!(candidate.song().year, Some(1965));
    assert_eq!(
        candidate.song().chart_title_id.as_deref(),
        Some("BLUS12345")
    );
    assert_eq!(candidate.song().ranks.guitar, Some(321));
    assert_eq!(candidate.song().ranks.bass, Some(0));
    assert_eq!(candidate.song().duration_ms, None);
    assert_eq!(candidate.song().vocal_parts, Some(2));
    assert!(!candidate.exists(&library).unwrap());
    assert!(!library.exists());
    let second = Candidate::open(&path).unwrap();
    fs::write(&path, b"changed").unwrap();
    assert_eq!(candidate.add_to(&library).unwrap(), Outcome::Added);
    assert_eq!(second.add_to(&library).unwrap(), Outcome::Duplicate);
    assert_eq!(fs::read(library.join("47-demo.zip")).unwrap(), bytes);
    for (id, key) in [(48, "demo"), (47, "other")] {
        let dta = DTA.replace("47", &id.to_string()).replace("demo", key);
        if key == "other" {
            fs::rename(library.join("47-demo.zip"), library.join("47-other.zip")).unwrap();
            fs::write(&path, &bytes).unwrap();
        } else {
            fs::write(&path, archive(&dta, None, None)).unwrap();
        }
        assert!(Candidate::open(&path).unwrap().exists(&library).unwrap());
    }
}

#[test]
fn browsing_and_removal_preserve_downloads_and_reject_replacements() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("download.zip");
    let library = dir.path().join("songs");
    let bytes = archive(DTA, None, Some("demo/gen/demo_keep.png_ps3"));
    fs::write(&source, &bytes).unwrap();
    assert!(song_library::list(&library).unwrap().is_empty());
    let install = || Candidate::open(&source).unwrap().add_to(&library).unwrap();
    assert_eq!(install(), Outcome::Added);
    let managed = library.join("47-demo.zip");
    let unrelated = library.join("89-unrelated.zip");
    fs::write(&unrelated, &bytes).unwrap();
    let first = song_library::list(&library).unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].song().id, 47);
    assert_eq!(first[0].song().chart_title_id.as_deref(), Some("BLUS12345"));
    assert!(first[0].song().cover.is_none());
    fs::write(
        &managed,
        archive(&DTA.replace("Test", "Different"), None, None),
    )
    .unwrap();
    assert!(first[0].remove_from(&library).is_err());
    assert!(managed.exists());
    let latest = song_library::list(&library).unwrap();
    latest[0].remove_from(&library).unwrap();
    assert!(song_library::list(&library).unwrap().is_empty());
    assert!(!managed.exists());
    assert_eq!(fs::read(&unrelated).unwrap(), bytes);
    assert_eq!(fs::read(&source).unwrap(), bytes);
    assert_eq!(install(), Outcome::Added);
}

#[test]
fn rejects_unsafe_paths_missing_assets_and_ambiguous_or_dynamic_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("input.zip");
    for bytes in [
        b"not a zip".to_vec(),
        archive(DTA, Some("../escape"), None),
        archive(DTA, Some("demo/unrelated.exe"), None),
        archive(DTA, Some("duplicate.dta"), None),
        archive(DTA, None, Some("demo/demo.mid.edat")),
        archive(
            &DTA.replace("songs/demo/demo", "songs/other/demo"),
            None,
            None,
        ),
        archive(&DTA.replace("47", "{do 47}"), None, None),
        archive(&DTA.replace("(0 1)", "(-1 1)"), None, None),
        archive(&DTA.replace("guitar", "unknown"), None, None),
        archive(&DTA.replace("47)", "47)(song_id 42)"), None, None),
        archive(&DTA.replace("beatles", "other"), None, None),
        archive(&"(".repeat(1000), None, None),
    ] {
        fs::write(&path, bytes).unwrap();
        assert!(Candidate::open(&path).is_err());
    }
    fs::File::create(&path)
        .unwrap()
        .set_len(129 * 1024 * 1024)
        .unwrap();
    assert!(matches!(Candidate::open(&path), Err(Problem::TooLarge)));
}

fn playable_record() -> String {
    DTA.replace(
        "(tracks",
        "(pans (-1.0 1.0)) (vols (0.0 0.0)) (cores (-1 1)) (tracks",
    )
    .replace(
        "(game_origin beatles)",
        "(game_origin beatles) (downloaded {do {run dangerous}}) (venue shea)",
    )
}

#[test]
fn quickplay_publishes_literals_and_retires_only_owned_content() {
    use song_library::quickplay::{Availability, publish};
    let root = tempfile::tempdir().unwrap();
    let library = root.path().join("library");
    let game = root.path().join("game/USRDIR");
    let source = root.path().join("demo.zip");
    fs::write(&source, archive(&playable_record(), None, None)).unwrap();
    Candidate::open(&source).unwrap().add_to(&library).unwrap();
    let content = game.join("band_imports/songs");
    let report = publish(&library, &game, |path| path.ends_with("demo.mid.edat")).unwrap();
    assert_eq!(report[&(47, "demo".into())], Availability::Published);
    let record = fs::read_to_string(content.join("songs.dta")).unwrap();
    assert!(record.contains("(downloaded TRUE)") && record.contains("(venue shea)"));
    assert!(record.contains("(name \"A & B (Live)\")"));
    assert!(!record.contains(['{', '}']) && !record.contains("dangerous"));
    assert!(content.join("demo/gen/demo.milo_ps3").is_file());
    assert!(content.join("demo/demo.mogg").is_file());
    let report = publish(&library, &game, |_| false).unwrap();
    assert_eq!(report[&(47, "demo".into())], Availability::ChartUnavailable);
    assert!(!content.exists());
    let entries = song_library::list(&library).unwrap();
    assert_eq!(entries.len(), 1);
    publish(&library, &game, |_| true).unwrap();
    entries[0].remove_from(&library).unwrap();
    publish(&library, &game, |_| true).unwrap();
    assert!(!content.exists());
    assert!(source.is_file());
    fs::create_dir_all(&content).unwrap();
    fs::write(content.join("user.txt"), "private").unwrap();
    assert!(publish(&library, &game, |_| true).is_err());
    assert_eq!(
        fs::read_to_string(content.join("user.txt")).unwrap(),
        "private"
    );
}

#[test]
fn malformed_audio_routing_and_path_injection_never_reach_the_guest() {
    for invalid in [
        playable_record().replace("guitar (0 1)", "guitar (0 2)"),
        playable_record().replace("venue shea", "venue ../wrong"),
        playable_record().replace("venue shea", "venue $world"),
        playable_record().replace("venue shea", "loading_sounds \"vo_../bad.mogg\""),
    ] {
        let root = tempfile::tempdir().unwrap();
        let library = root.path().join("library");
        let game = root.path().join("game/USRDIR");
        let source = root.path().join("demo.zip");
        fs::write(&source, archive(&invalid, None, None)).unwrap();
        Candidate::open(&source).unwrap().add_to(&library).unwrap();
        let report = song_library::quickplay::publish(&library, &game, |_| true).unwrap();
        assert_eq!(
            report[&(47, "demo".into())],
            song_library::quickplay::Availability::PreparationFailed
        );
        assert!(!game.join("band_imports").exists());
    }
}

#[test]
fn a_later_content_scan_can_publish_a_previously_unavailable_chart() {
    use song_library::quickplay::{Availability, publish};
    let temp = tempfile::tempdir().unwrap();
    let library = temp.path().join("library");
    let game = temp.path().join("game/USRDIR");
    let source = temp.path().join("demo.zip");
    fs::write(&source, archive(&playable_record(), None, None)).unwrap();
    Candidate::open(&source).unwrap().add_to(&library).unwrap();
    let destination = game.join("band_imports/songs");
    for ready in [false, true] {
        let report = publish(&library, &game, |chart| {
            assert!(chart.is_file());
            assert!(!chart.with_file_name("demo.mogg").exists());
            assert!(!chart.with_file_name("gen").exists());
            ready
        })
        .unwrap();
        let expected = if ready {
            Availability::Published
        } else {
            Availability::ChartUnavailable
        };
        assert_eq!(report[&(47, "demo".into())], expected);
        assert_eq!(destination.join("songs.dta").is_file(), ready);
        assert_eq!(destination.join("demo/demo.mogg").is_file(), ready);
        assert_eq!(destination.join("demo/demo.mid.edat").is_file(), ready);
    }
}

fn custom_chart(size: u64) -> [u8; 144] {
    let mut header = [0; 144];
    header[..4].copy_from_slice(b"NPD\0");
    header[4..8].copy_from_slice(&2_u32.to_be_bytes());
    header[8..12].copy_from_slice(&3_u32.to_be_bytes());
    header[16..52].copy_from_slice(b"UP0006-BLUS30282_00-RBBRBCDLCCCF0002");
    header[128..132].copy_from_slice(&12_u32.to_be_bytes());
    header[132..136].copy_from_slice(&16384_u32.to_be_bytes());
    header[136..144].copy_from_slice(&size.to_be_bytes());
    header
}

#[test]
fn live_refresh_checks_the_selection_before_replacing_the_current_pack() {
    use song_library::quickplay::{Availability, publish_live};
    let root = tempfile::tempdir().unwrap();
    let library = root.path().join("library");
    let game = root.path().join("game/USRDIR");
    let source = root.path().join("custom.zip");
    fs::write(
        &source,
        archive_with_chart(&playable_record(), None, None, &custom_chart(128)),
    )
    .unwrap();
    Candidate::open(&source).unwrap().add_to(&library).unwrap();
    let selected = song_library::list(&library).unwrap();
    let report = publish_live(&library, &game, &selected).unwrap();
    assert_eq!(report[&(47, "demo".into())], Availability::Published);
    let manifest = game.join("CCF0001/songs/songs.dta");
    let previous = fs::read(&manifest).unwrap();
    selected[0].remove_from(&library).unwrap();
    assert!(publish_live(&library, &game, &selected).is_err());
    assert_eq!(fs::read(&manifest).unwrap(), previous);

    // A generic package needs the startup reader. Preserve the last live pack.
    fs::write(&source, archive(&playable_record(), None, None)).unwrap();
    Candidate::open(&source).unwrap().add_to(&library).unwrap();
    let generic = song_library::list(&library).unwrap();
    assert!(publish_live(&library, &game, &generic).is_err());
    assert_eq!(fs::read(&manifest).unwrap(), previous);
    generic[0].remove_from(&library).unwrap();
    assert!(publish_live(&library, &game, &[]).unwrap().is_empty());
    assert!(!manifest.exists());
    assert!(source.exists());
}

#[test]
fn native_pack_preserves_the_chart_and_defers_opening_it_to_song_load() {
    use song_library::quickplay::{Availability, publish};
    let root = tempfile::tempdir().unwrap();
    let library = root.path().join("library");
    let game = root.path().join("game/USRDIR");
    let source = root.path().join("custom.zip");
    let chart = custom_chart(128);
    fs::write(
        &source,
        archive_with_chart(&playable_record(), None, None, &chart),
    )
    .unwrap();
    Candidate::open(&source).unwrap().add_to(&library).unwrap();
    let songs = game.join("CCF0001/songs");
    for _ in 0..2 {
        let report = publish(&library, &game, |_| unreachable!()).unwrap();
        assert_eq!(report[&(47, "demo".into())], Availability::Published);
        let expected = [chart.as_slice(), &[0; 300]].concat();
        assert_eq!(
            fs::read(songs.join("demo/demo.mid.edat")).unwrap(),
            expected
        );
        let record = fs::read_to_string(songs.join("songs.dta")).unwrap();
        assert_eq!(record.matches("(song_id 47)").count(), 1);
        assert!(!record.contains("dangerous"));
        assert!(!game.join("band_imports").exists());
        fs::write(songs.join("demo/demo.mid.edat.dec"), b"runtime cache").unwrap();
    }
    song_library::list(&library).unwrap()[0]
        .remove_from(&library)
        .unwrap();
    publish(&library, &game, |_| unreachable!()).unwrap();
    assert!(!songs.exists());
}

#[test]
fn truncated_charts_and_existing_native_packs_prevent_publication() {
    use song_library::quickplay::{Availability, publish};
    let root = tempfile::tempdir().unwrap();
    let library = root.path().join("library");
    let game = root.path().join("game/USRDIR");
    let songs = game.join("CCF0001/songs");
    let source = root.path().join("custom.zip");
    for size in [0, u64::MAX, 128] {
        if size == 128 {
            fs::create_dir_all(&songs).unwrap();
            fs::write(songs.join("songs.dta"), "existing").unwrap();
        }
        fs::write(
            &source,
            archive_with_chart(&playable_record(), None, None, &custom_chart(size)),
        )
        .unwrap();
        Candidate::open(&source).unwrap().add_to(&library).unwrap();
        let report = publish(&library, &game, |_| unreachable!()).unwrap();
        assert_eq!(
            report[&(47, "demo".into())],
            Availability::PreparationFailed
        );
        assert!(!songs.join("demo").exists());
        song_library::list(&library).unwrap()[0]
            .remove_from(&library)
            .unwrap();
    }
    publish(&library, &game, |_| unreachable!()).unwrap();
    assert_eq!(
        fs::read_to_string(songs.join("songs.dta")).unwrap(),
        "existing"
    );
}

#[test]
fn manual_additions_to_a_generated_pack_survive_refresh_and_removal() {
    use song_library::quickplay::{Availability, publish};
    let root = tempfile::tempdir().unwrap();
    let library = root.path().join("library");
    let game = root.path().join("game/USRDIR");
    let source = root.path().join("custom.zip");
    fs::write(
        &source,
        archive_with_chart(&playable_record(), None, None, &custom_chart(128)),
    )
    .unwrap();
    Candidate::open(&source).unwrap().add_to(&library).unwrap();
    let refresh = || publish(&library, &game, |_| unreachable!()).unwrap();
    assert_eq!(refresh()[&(47, "demo".into())], Availability::Published);
    let extra = game.join("CCF0001/songs/manual.dta");
    fs::write(&extra, "external").unwrap();
    assert_eq!(
        refresh()[&(47, "demo".into())],
        Availability::PreparationFailed
    );
    song_library::list(&library).unwrap()[0]
        .remove_from(&library)
        .unwrap();
    refresh();
    assert_eq!(fs::read_to_string(extra).unwrap(), "external");
}
