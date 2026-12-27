//! Read the presentation art from the mounted disc. Never persist it in
//! the executable or require an installed game to render the fallback.
use super::{HEIGHT, WIDTH};
use resvg::tiny_skia::{Color, Pixmap};
use std::io::Read;

const MAX_BYTES: u64 = 12 * 1024 * 1024;

pub(super) fn from_disc() -> Option<Pixmap> {
    let root = std::path::PathBuf::from(std::env::var_os("PS3_VFS_ROOT")?);
    let file = std::fs::File::open(root.join("PS3_GAME/PIC1.PNG")).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    decode(&bytes)
}

fn decode(bytes: &[u8]) -> Option<Pixmap> {
    // Bound the decoded allocation before passing the stream to the PNG reader.
    if bytes.len() as u64 > MAX_BYTES
        || bytes.get(..16)? != b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"
        || bytes.get(16..20)? != WIDTH.to_be_bytes()
        || bytes.get(20..24)? != HEIGHT.to_be_bytes()
    {
        return None;
    }
    Pixmap::decode_png(bytes).ok()
}

pub(super) fn fallback() -> Option<Pixmap> {
    let mut frame = Pixmap::new(WIDTH, HEIGHT)?;
    frame.fill(Color::from_rgba8(4, 11, 29, 255));
    Some(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_dimensions_and_handles_missing_or_corrupted_image_bytes() {
        let mut png = fallback().unwrap().encode_png().unwrap();
        assert!(decode(&png).is_some());
        assert!(decode(&png[..12]).is_none());
        assert!(decode(&png[..28]).is_none());
        png[16..20].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(decode(&png).is_none());
    }
}
