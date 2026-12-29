//! Convert verified PS3 artwork to a Windows icon directory and PNG frames.
//! No artwork is compiled into the installer or written beside the game.
use crate::{Edition, disc};
use image::{DynamicImage, ImageFormat, RgbaImage, imageops};
use std::{
    fs::File,
    io::{self, Cursor},
    path::Path,
};

const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

pub(crate) struct IconGroup {
    pub directory: Vec<u8>,
    pub frames: Vec<(u16, Vec<u8>)>,
}

pub(crate) fn from_disc(root: &Path) -> io::Result<IconGroup> {
    let asset = disc::assets(Edition::mounted(root)?)?
        .into_iter()
        .find(|asset| asset.path == "PS3_GAME/ICON0.PNG")
        .ok_or_else(|| io::Error::other("Missing icon manifest entry"))?;
    let mut bytes = Vec::new();
    disc::transfer(
        asset,
        &mut File::open(root.join(asset.path))?,
        &mut bytes,
        &mut [0; 8192],
        &mut |_| Ok(()),
    )?;
    let artwork =
        image::load_from_memory_with_format(&bytes, ImageFormat::Png).map_err(io::Error::other)?;
    encode(&artwork)
}

pub(crate) fn encode(artwork: &DynamicImage) -> io::Result<IconGroup> {
    // GRPICONDIR uses a 16-bit resource ID in place of each ICO file offset.
    let mut directory = vec![0, 0, 1, 0];
    directory.extend((SIZES.len() as u16).to_le_bytes());
    let mut frames = Vec::with_capacity(SIZES.len());
    for (id, size) in (1u16..).zip(SIZES) {
        let fitted = artwork
            .resize(size, size, imageops::FilterType::Lanczos3)
            .into_rgba8();
        let mut square = RgbaImage::new(size, size);
        imageops::replace(
            &mut square,
            &fitted,
            i64::from((size - fitted.width()) / 2),
            i64::from((size - fitted.height()) / 2),
        );
        let mut png = Cursor::new(Vec::new());
        square
            .write_to(&mut png, ImageFormat::Png)
            .map_err(io::Error::other)?;
        let png = png.into_inner();
        // A zero width and height encode 256 pixels.
        directory.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        directory.extend((png.len() as u32).to_le_bytes());
        directory.extend(id.to_le_bytes());
        frames.push((id, png));
    }
    Ok(IconGroup { directory, frames })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_resource_keeps_the_complete_wide_artwork_and_transparent_padding() -> io::Result<()> {
        let art = DynamicImage::ImageRgba8(RgbaImage::from_pixel(
            320,
            176,
            image::Rgba([230, 50, 0, 255]),
        ));
        let group = encode(&art)?;
        assert_eq!(&group.directory[..6], &[0, 0, 1, 0, 9, 0]);
        assert_eq!(group.directory.len(), 6 + SIZES.len() * 14);
        assert_eq!(group.frames.len(), SIZES.len());
        for ((entry, (id, png)), size) in group.directory[6..]
            .chunks_exact(14)
            .zip(group.frames)
            .zip(SIZES)
        {
            assert_eq!(&entry[..2], &[size as u8; 2]);
            assert_eq!(&entry[8..12], &(png.len() as u32).to_le_bytes());
            assert_eq!(&entry[12..], &id.to_le_bytes());
            let pixels = image::load_from_memory(png.as_slice())
                .map_err(io::Error::other)?
                .into_rgba8();
            assert_eq!(pixels.dimensions(), (size, size));
            let margin = (size - (size * 176 + 160) / 320) / 2;
            assert_eq!(pixels[(0, margin - 1)][3], 0);
            for x in [0, size - 1] {
                assert_eq!(pixels[(x, margin)].0, [230, 50, 0, 255]);
                assert_eq!(pixels[(x, size - 1)][3], 0);
            }
        }
        Ok(())
    }
}
