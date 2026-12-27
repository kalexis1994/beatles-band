//! Export exactly the same path data as the live Windows adapter.
use input_prompts::{controls::Device, cursor, device_icons::DeviceIcon, glyphs, guide};
use resvg::{tiny_skia, usvg};
use std::{error::Error, fs, path::PathBuf};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn pointer_png(size: u32) -> Result<Vec<u8>> {
    let tree = usvg::Tree::from_str(cursor::POINTER, &usvg::Options::default())?;
    let mut pixels = tiny_skia::Pixmap::new(size, size).ok_or("Cursor size is invalid")?;
    let scale = size as f32 / 64.;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixels.as_mut(),
    );
    Ok(pixels.encode_png()?)
}

fn windows_pointer() -> Result<Vec<u8>> {
    let sizes = [32u32, 40, 48, 64, 80, 96, 128];
    let mut directory = vec![0, 0, 2, 0];
    directory.extend(u16::try_from(sizes.len())?.to_le_bytes());
    let mut images = vec![];
    for size in sizes {
        let png = pointer_png(size)?;
        let edge = u8::try_from(size)?;
        directory.extend([edge, edge, 0, 0]);
        for point in [cursor::HOTSPOT.0, cursor::HOTSPOT.1] {
            directory.extend(u16::try_from((point * size + 32) / 64)?.to_le_bytes());
        }
        directory.extend(u32::try_from(png.len())?.to_le_bytes());
        directory.extend(u32::try_from(6 + 16 * sizes.len() + images.len())?.to_le_bytes());
        images.extend(png);
    }
    directory.extend(images);
    Ok(directory)
}

fn main() -> Result<()> {
    let root = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("Expected output directory")?,
    );
    let symbols = root.join("svg");
    fs::create_dir_all(&symbols)?;
    fs::write(root.join("cursor.svg"), cursor::POINTER)?;
    fs::write(root.join("cursor.cur"), windows_pointer()?)?;
    fs::write(root.join("cursor.png"), pointer_png(256)?)?;
    let mut html = String::from(include_str!("controls.html"));
    for (key, device) in [
        ("keyboard", Device::Keyboard),
        ("mouse", Device::Mouse),
        ("xbox", Device::Xbox),
        ("dualsense", Device::DualSense),
    ] {
        let legend = guide::legend(device);
        fs::write(symbols.join(format!("guide-{key}.svg")), &legend)?;
        html = html.replace(&format!("@{key}@"), &legend);
    }
    let mut strip = String::new();
    for icon in DeviceIcon::ALL {
        let name = icon.name();
        let svg = icon.svg();
        fs::write(symbols.join(format!("device-{name}.svg")), svg)?;
        strip.push_str(&format!(r#"<span title="device-{name}">{svg}</span>"#));
    }
    for (name, glyph) in glyphs::collection() {
        let svg = glyph.svg();
        fs::write(symbols.join(format!("{name}.svg")), &svg)?;
        strip.push_str(&format!(
            r#"<span title="{name}" class="{}">{svg}</span>"#,
            name
        ));
    }
    let pointer =
        cursor::POINTER.replace("width=\"64\" height=\"64\"", "width=\"40\" height=\"40\"");
    let uri = pointer
        .as_bytes()
        .iter()
        .map(|byte| format!("%{byte:02X}"))
        .collect::<String>();
    html = html
        .replace("@symbols@", &strip)
        .replace("@pointer@", cursor::POINTER)
        .replace("@cursor@", &uri);
    fs::write(root.join("controls.html"), html)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directory_points_to_complete_png_images() -> Result<()> {
        let bytes = windows_pointer()?;
        assert_eq!(&bytes[..6], &[0, 0, 2, 0, 7, 0]);
        for entry in bytes[6..6 + 7 * 16].as_chunks::<16>().0 {
            let start = u32::from_le_bytes(entry[12..16].try_into()?) as usize;
            let len = u32::from_le_bytes(entry[8..12].try_into()?) as usize;
            let image = tiny_skia::Pixmap::decode_png(&bytes[start..start + len])?;
            assert_eq!(image.width(), u32::from(entry[0]));
            assert_eq!(image.height(), u32::from(entry[1]));
        }
        Ok(())
    }
}
