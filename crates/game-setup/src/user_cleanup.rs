//! Only category bits cross the MSI transaction boundary. Never accept a
//! filesystem path from a property, an import manifest or the game settings.
use std::{fs, io, path::Path};

pub(crate) const CATEGORIES: [(&str, &[&str]); 5] = [
    ("ErasePreferences", &["Config", "Profiles"]),
    ("EraseSaves", &["Saves"]),
    ("EraseSongs", &["Songs"]),
    ("EraseCache", &["Cache"]),
    ("EraseModules", &["Modules"]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Selection(u32);

impl Selection {
    pub fn from_bits(bits: u32) -> Option<Self> {
        (1..1 << CATEGORIES.len())
            .contains(&bits)
            .then_some(Self(bits))
    }

    pub fn bits(self) -> u32 {
        self.0
    }

    pub fn includes(self, index: usize) -> bool {
        index < CATEGORIES.len() && self.0 & (1 << index) != 0
    }

    pub fn erase(self, account: &Path) -> io::Result<()> {
        if !account.is_absolute() {
            return Err(io::Error::other("Expected local application data"));
        }
        let root = account.join("The Beatle Band");
        if !root.try_exists()? {
            return Ok(());
        }
        crate::import::check_directory(&root)?;
        let mut selected = Vec::new();
        for (index, (_, folders)) in CATEGORIES.iter().enumerate() {
            if self.includes(index) {
                for folder in *folders {
                    let path = root.join(folder);
                    if path.try_exists()? {
                        crate::import::check_directory(&path)?;
                        selected.push(path);
                    }
                }
            }
        }
        // Keep migration markers so old installation files cannot restore
        // deliberately erased settings or saves on a subsequent launch.
        for path in selected {
            fs::remove_dir_all(path)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_checked_categories_are_removed() -> io::Result<()> {
        assert_eq!(Selection::from_bits(0), None);
        assert_eq!(Selection::from_bits(32), None);
        for bits in 1..32 {
            let temp = tempfile::tempdir()?;
            let root = temp.path().join("The Beatle Band");
            for folder in [
                "Config", "Profiles", "Saves", "Songs", "Cache", "Modules", "Other",
            ] {
                fs::create_dir_all(root.join(folder))?;
                fs::write(root.join(folder).join("example"), b"keep")?;
            }
            let selection =
                Selection::from_bits(bits).ok_or_else(|| io::Error::other("Missing selection"))?;
            assert_eq!(selection.bits(), bits);
            selection.erase(temp.path())?;
            selection.erase(temp.path())?;
            for (folder, mask) in [
                ("Config", 1),
                ("Profiles", 1),
                ("Saves", 2),
                ("Songs", 4),
                ("Cache", 8),
                ("Modules", 16),
                ("Other", 0),
            ] {
                assert_eq!(root.join(folder).exists(), bits & mask == 0);
            }
        }
        Ok(())
    }

    #[test]
    fn invalid_categories_stop_cleanup_before_any_deletion() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("The Beatle Band");
        fs::create_dir_all(root.join("Config"))?;
        fs::write(root.join("Songs"), b"unrelated")?;
        assert!(Selection(5).erase(temp.path()).is_err());
        assert!(root.join("Config").exists());
        assert!(Selection(1).erase(Path::new("relative")).is_err());
        Ok(())
    }
}
