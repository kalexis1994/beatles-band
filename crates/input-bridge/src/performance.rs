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

    #[cfg(any(windows, target_os = "linux", test))]
    pub(crate) fn name(&self) -> &str {
        // Only the canonical ASCII symbol participates in the cache path.
        std::str::from_utf8(&self.0)
            .unwrap_or_default()
            .trim_end_matches('\0')
    }
}

/// Record accepted Vulkan presents without blocking on guest UI inspection.
/// Timestamps are host queue times, not physical scanout times.
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_trace_vulkan_present(
    host_seconds: f64,
    blocked_seconds: f64,
    slot_seconds: f64,
    acquire_seconds: f64,
    present_seconds: f64,
) {
    use std::io::Write;
    let [full, first, second, other] = crate::render_pacing::vulkan::PASSES.totals();
    let stage = crate::INPUT.try_lock().ok().map(|input| {
        if input.menu.playing() {
            input.stage
        } else {
            Stage::Idle
        }
    });
    let label = match &stage {
        Some(Stage::Playing(song)) => song.name(),
        Some(_) => "outside",
        None => "unavailable",
    };
    // Emit a single write so the SDK's concurrent C diagnostics cannot
    // interrupt the timestamp fields between formatting operations.
    let line = format!(
        "[vk-present] {host_seconds:.6} {blocked_seconds:.6} {label} {full} {first} {second} {other} {slot_seconds:.6} {acquire_seconds:.6} {present_seconds:.6}\n"
    );
    let _ = std::io::stderr().lock().write_all(line.as_bytes());
}
