use super::*;

#[test]
fn reusable_only_for_the_same_executable_and_intact_snapshot() -> io::Result<()> {
    let path = std::env::temp_dir().join(format!("band-driver-{}.bin", std::process::id()));
    let mut archive = Archive { path, build: 1 };
    archive.save(b"first")?;
    assert_eq!(archive.load()?, b"first");
    archive.build = 2;
    assert!(archive.load().is_err());
    archive.save(b"expanded")?;
    assert!(archive.save(&[]).is_err());
    assert_eq!(archive.load()?, b"expanded");
    let mut bytes = fs::read(&archive.path)?;
    bytes[HEADER_BYTES] ^= 1;
    fs::write(&archive.path, bytes)?;
    assert!(archive.load().is_err());
    fs::write(&archive.path, b"partial")?;
    assert!(archive.load().is_err());
    fs::remove_file(archive.path)
}
