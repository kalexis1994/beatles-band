//! Copy the selected song out of guest memory before handing it to the renderer.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Stage {
    #[default]
    Idle,
    Selected(Song),
    Loading(Song),
    Playing(Song),
}

#[cfg(any(windows, test))]
impl Stage {
    pub(crate) fn song(self) -> Option<Song> {
        match self {
            Self::Idle => None,
            Self::Selected(song) | Self::Loading(song) | Self::Playing(song) => Some(song),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Song([u8; 64]);

impl Song {
    pub(crate) fn parse(mut bytes: [u8; 64]) -> Option<Self> {
        let end = bytes.iter().position(|&byte| byte == 0)?;
        if end == 0
            || matches!(&bytes[..end], b"any" | b"random")
            || !bytes[..end]
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
        {
            return None;
        }
        bytes[end..].fill(0);
        Some(Self(bytes))
    }

    #[cfg(any(windows, test))]
    pub(crate) fn name(&self) -> &str {
        // Only the canonical ASCII symbol participates in the cache path.
        std::str::from_utf8(&self.0)
            .unwrap_or_default()
            .trim_end_matches('\0')
    }
}
