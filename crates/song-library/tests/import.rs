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
    file("demo/demo.mid.edat", b"NPD\0");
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
