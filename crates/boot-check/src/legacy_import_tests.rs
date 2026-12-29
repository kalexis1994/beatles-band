use super::*;

fn write(root: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let path = root.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes)
}

#[test]
fn migrates_both_regions_without_restoring_deleted_songs() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let legacy = temp.path().join("legacy");
    let root = temp.path().join("user");
    for (name, value) in [
        ("audio.json", "audio"),
        ("controls.json", "keys"),
        ("profile.json", "name"),
        ("songs/extra.ZIP", "archive"),
        ("songs/.lock", "skip"),
        ("play/gamedata/trophies/test.json", "trophy"),
        ("play/scratch/test", "cache"),
    ] {
        write(&legacy, name, value.as_bytes())?;
    }
    for (session, region) in [("play", "BLES00532"), ("vulkan", "BLUS30282")] {
        let slot = format!("{session}/gamedata/{SAVE_DIRECTORY}/{region}-AUTOSAVE");
        write(&legacy, &format!("{slot}/TBRB.SAV"), region.as_bytes())?;
        write(&legacy, &format!("{slot}/PARAM.SFO"), b"metadata")?;
    }
    crate::user_data::initialize(&legacy, &root)?;
    assert_eq!(fs::read(root.join("Config/audio.json"))?, b"audio");
    assert_eq!(fs::read(root.join("Profiles/profile.json"))?, b"name");
    assert_eq!(fs::read(root.join("Saves/trophies/test.json"))?, b"trophy");
    assert!(!root.join("Songs/.lock").exists());
    assert!(!root.join("Cache/play/scratch/test").exists());
    for region in ["BLES00532", "BLUS30282"] {
        let slot = root
            .join("Saves")
            .join(SAVE_DIRECTORY)
            .join(format!("{region}-AUTOSAVE"));
        assert_eq!(fs::read(slot.join("TBRB.SAV"))?, region.as_bytes());
        assert_eq!(fs::read(slot.join("PARAM.SFO"))?, b"metadata");
    }
    fs::remove_file(root.join("Songs/extra.ZIP"))?;
    migrate(&legacy, &root)?;
    assert!(!root.join("Songs/extra.ZIP").exists());
    assert_eq!(fs::read(legacy.join("songs/extra.ZIP"))?, b"archive");
    Ok(())
}

#[test]
fn interrupted_migration_retries_without_overwriting_or_merging_existing_slots() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let legacy = temp.path().join("old");
    let root = temp.path().join("user");
    write(&legacy, "display.json", b"old")?;
    write(&root, "Config/display.json", b"new")?;
    let old = legacy.join("hdd0/home/00000001/savedata/BLES00532-AUTOSAVE");
    write(&old, "TBRB.SAV", b"old")?;
    write(&old, "PARAM.SFO", b"old")?;
    let slot = root
        .join("Saves")
        .join(SAVE_DIRECTORY)
        .join("BLES00532-AUTOSAVE");
    fs::create_dir_all(&slot)?;
    assert!(crate::user_data::initialize(&legacy, &root).is_err());
    assert!(!root.join(COMPLETE).exists());
    write(&slot, "TBRB.SAV", b"new")?;
    migrate(&legacy, &root)?;
    assert_eq!(fs::read(slot.join("TBRB.SAV"))?, b"new");
    assert!(!slot.join("PARAM.SFO").exists());
    assert_eq!(fs::read(root.join("Config/display.json"))?, b"new");
    assert!(root.join(COMPLETE).exists());
    Ok(())
}
