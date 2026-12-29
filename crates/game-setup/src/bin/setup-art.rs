//! Generate the native MSI bitmap from the project's original vector artwork.
use resvg::{tiny_skia, usvg};
use std::{env, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    let dir = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or_else(|| io::Error::other("Expected output directory"))?,
    );
    fs::create_dir_all(&dir)?;
    let mut options = usvg::Options::default();
    let windows =
        env::var_os("WINDIR").ok_or_else(|| io::Error::other("Windows fonts unavailable"))?;
    options
        .fontdb_mut()
        .load_font_data(fs::read(PathBuf::from(windows).join("Fonts/georgiab.ttf"))?);
    let tree = usvg::Tree::from_str(
        include_str!("../../../../installer/windows/sleeve.svg"),
        &options,
    )
    .map_err(io::Error::other)?;
    let size = tree.size().to_int_size();
    let mut image = tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| io::Error::other("Invalid sleeve size"))?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut image.as_mut());
    image
        .save_png(dir.join("sleeve.png"))
        .map_err(io::Error::other)?;
    let mut bitmap = Vec::from(*b"BM");
    let stride = (size.width() * 3).next_multiple_of(4);
    for value in [
        54 + stride * size.height(),
        0,
        54,
        40,
        size.width(),
        size.height(),
        (24 << 16) | 1,
        0,
        stride * size.height(),
        3780,
        3780,
        0,
        0,
    ] {
        bitmap.extend(value.to_le_bytes());
    }
    for row in image.pixels().chunks_exact(size.width() as usize).rev() {
        for pixel in row {
            bitmap.extend([pixel.blue(), pixel.green(), pixel.red()]);
        }
        bitmap.resize(bitmap.len() + (stride - size.width() * 3) as usize, 0);
    }
    fs::write(dir.join("sleeve.bmp"), bitmap)
}
