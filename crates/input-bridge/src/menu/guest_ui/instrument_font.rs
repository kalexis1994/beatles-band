//! Read the same instrument glyphs used by the native slot labels, even
//! before MatchmakingScreen loads. The game owns the assets on disk.
use band_lobby::PerformanceRole;
use flate2::read::DeflateDecoder;
use resvg::tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
    sync::OnceLock,
};

const WIDTH: usize = 1024;
const HEIGHT: usize = 512;
const CELL: usize = 128;
const GLYPHS: &[u8; 6] = b"BGDV23";
const DIRECTORY: &[u8] = b"instrument_icons_in_game.dir";
const FONT: &[u8] = b"instrument_icons_in_game.font";
const IMAGE: &[u8] = b"../image/instrument_icons.bmp";
static FONT_CACHE: OnceLock<Option<InstrumentFont>> = OnceLock::new();

struct InstrumentFont(Vec<Pixmap>);

pub(super) fn glyph(role: PerformanceRole, parts: Option<u8>) -> u8 {
    match (role, parts) {
        (PerformanceRole::Bass, _) => b'B',
        (PerformanceRole::Guitar, _) => b'G',
        (PerformanceRole::Drums, _) => b'D',
        (PerformanceRole::Vocals, Some(2)) => b'2',
        (PerformanceRole::Vocals, Some(3)) => b'3',
        (PerformanceRole::Vocals, _) => b'V',
    }
}

/// Called on the library I/O worker, never during a frame or pad report.
pub(super) fn prepare() {
    FONT_CACHE.get_or_init(|| {
        let root = std::env::var_os("PS3_VFS_ROOT")?;
        let font = load(Path::new(&root));
        if font.is_none() {
            eprintln!("[songs] Cannot validate instrument_icons_in_game, keeping instrument names")
        }
        font
    });
}

fn load(root: &Path) -> Option<InstrumentFont> {
    // BLES00532 v1.00 resource locator. Verify the package, directory,
    // texture format, font identity and character map before using it.
    let mut file = File::open(root.join("PS3_GAME/USRDIR/gen/main_ps3_2.ark")).ok()?;
    file.seek(SeekFrom::Start(37_446_299)).ok()?;
    let bytes = package(file)?;
    parse(&bytes)
}

fn package(mut file: impl Read) -> Option<Vec<u8>> {
    let mut header = [0; 0x810];
    file.read_exact(&mut header).ok()?;
    if header[..12] != [0xaf, 0xde, 0xbe, 0xcb, 0x10, 8, 0, 0, 2, 0, 0, 0] {
        return None;
    }
    let mut bytes = Vec::new();
    for field in header[16..24].chunks_exact(4) {
        let length = u64::from(u32::from_le_bytes(field.try_into().ok()?));
        if !(1..=1_048_576).contains(&length) {
            return None;
        }
        let mut compressed = vec![0; length as usize];
        file.read_exact(&mut compressed).ok()?;
        DeflateDecoder::new(compressed.as_slice())
            .take(1_048_577)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() > 1_048_576 {
            return None;
        }
    }
    Some(bytes)
}

fn after<'a>(bytes: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    let offset = memchr::memmem::find(bytes, name)?;
    bytes.get(offset + name.len()..)
}

fn parse(bytes: &[u8]) -> Option<InstrumentFont> {
    let dir = bytes
        .strip_prefix(b"\0\0\0\x19\0\0\0\x0aUILabelDir\0\0\0\x1c")?
        .strip_prefix(DIRECTORY)?;
    let header = after(dir, IMAGE)?.get(9..)?;
    if !header.starts_with(&[1, 8, 0, 0, 0, 24, 5, 4, 0, 2, 0, 4, 0]) {
        return None;
    }
    let pixels = header.get(32..32 + WIDTH * HEIGHT)?;
    let font = after(header.get(32 + WIDTH * HEIGHT..)?, FONT)?;
    if !font.starts_with(&[
        1, 0, 0, 0, 4, 0, 0, 0, 2, 0, 0x3e, 0, 0, 0, 0x3e, 0x80, 0, 0, 0, 0, 1, 0,
    ]) {
        return None;
    }
    let map = font.get(22..22 + 256 * 18)?;
    GLYPHS
        .iter()
        .map(|&code| {
            let start = usize::from(code) * 18;
            let [x, y] = coordinates(code, map.get(start..start + 18)?)?;
            decode(pixels, x, y)
        })
        .collect::<Option<Vec<_>>>()
        .map(InstrumentFont)
}

/// RndFont v17 stores a UTF-16 key, normalized UV and two advance metrics.
fn coordinates(code: u8, record: &[u8]) -> Option<[usize; 2]> {
    if record.get(..2)? != [0, code] {
        return None;
    }
    let axis = |field: &[u8], extent: usize| {
        let origin = f32::from_be_bytes(field.try_into().ok()?) * extent as f32;
        (origin.is_finite()
            && origin >= 0.
            && origin.fract() == 0.
            && origin <= (extent - CELL) as f32
            && (origin as usize).is_multiple_of(4))
        .then_some(origin as usize)
    };
    Some([
        axis(record.get(2..6)?, WIDTH)?,
        axis(record.get(6..10)?, HEIGHT)?,
    ])
}

fn decode(pixels: &[u8], x: usize, y: usize) -> Option<Pixmap> {
    let mut blocks = Vec::with_capacity(CELL * CELL);
    for row in (y..y + CELL).step_by(4) {
        let offset = row * WIDTH + x * 4;
        blocks.extend_from_slice(pixels.get(offset..offset + CELL * 4)?);
    }
    let mut bgra = vec![0; CELL * CELL];
    texture2ddecoder::decode_bc3(&blocks, CELL, CELL, &mut bgra).ok()?;
    let mut rgba = Vec::with_capacity(CELL * CELL * 4);
    for pixel in bgra {
        let [b, g, r, a] = pixel.to_le_bytes();
        let premultiply = |v| ((u16::from(v) * u16::from(a) + 127) / 255) as u8;
        rgba.extend([premultiply(r), premultiply(g), premultiply(b), a]);
    }
    Pixmap::from_vec(rgba, IntSize::from_wh(CELL as u32, CELL as u32)?)
}

pub(super) fn draw(image: &mut Pixmap, code: u8, center: [usize; 2], side: usize) {
    let Some(Some(font)) = FONT_CACHE.get() else {
        return;
    };
    let Some(index) = GLYPHS.iter().position(|&ch| ch == code) else {
        return;
    };
    let scale = side as f32 / CELL as f32;
    let [x, y] = center.map(|axis| axis as f32 - side as f32 / 2.);
    let paint = PixmapPaint {
        quality: FilterQuality::Bicubic,
        ..Default::default()
    };
    image.draw_pixmap(
        0,
        0,
        font.0[index].as_ref(),
        &paint,
        Transform::from_row(scale, 0., 0., scale, x, y),
        None,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glyphs_follow_validated_font_records() {
        let mut record = [0; 18];
        record[1] = b'G';
        record[2..6].copy_from_slice(&0.5_f32.to_be_bytes());
        assert_eq!(coordinates(b'G', &record), Some([512, 0]));
        assert_eq!(coordinates(b'B', &record), None);
        record[2..6].copy_from_slice(&1_f32.to_be_bytes());
        assert_eq!(coordinates(b'G', &record), None);
        assert!(parse(&[0; 64]).is_none());
        assert!(package(&[0; 256][..]).is_none());
        assert!(decode(&[], 0, 0).is_none());
    }
    #[test]
    fn harmonies_choose_the_authored_voice_variants() {
        assert_eq!(
            [1, 2, 3].map(|n| glyph(PerformanceRole::Vocals, Some(n))),
            *b"V23"
        )
    }
}
