//! Decode uncompressed guest surfaces straight into an unused D3D12 upload
//! range. Validate the whole chain before writing its first pixel.
#[allow(unsafe_code)]
mod bridge;
mod pixels;
#[cfg(test)]
mod tests;

use pixels::Format;
use std::mem::MaybeUninit;

const MAX_MIPS: usize = 14;
type Texel = MaybeUninit<[u8; 4]>;

#[repr(C)]
struct Source {
    format: u32,
    width: u32,
    height: u32,
    mip_count: u32,
    // Zero denotes a swizzled surface, otherwise the linear byte stride.
    pitch: u32,
    remap: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Extent {
    width: u32,
    height: u32,
    offset_bytes: u32,
}

#[derive(Default, Clone, Copy)]
struct Level {
    extent: Extent,
    source_start: usize,
    source_end: usize,
    row_texels: usize,
}

struct Chain {
    format: Format,
    levels: [Level; MAX_MIPS],
    count: usize,
    upload_bytes: usize,
}

impl Source {
    fn plan(&self, source_bytes: usize, capacity: usize) -> Option<Chain> {
        let format = Format::parse(self.format)?;
        let mut width = self.width;
        let mut height = self.height;
        if !(1..=4096).contains(&width)
            || !(1..=4096).contains(&height)
            || !(1..=MAX_MIPS as u32).contains(&self.mip_count)
            || (self.pitch == 0 && !(width.is_power_of_two() && height.is_power_of_two()))
            || (self.pitch != 0 && self.mip_count != 1)
        {
            return None;
        }
        let mut chain = Chain {
            format,
            levels: [Level::default(); MAX_MIPS],
            count: 0,
            upload_bytes: 0,
        };
        let mut source_start = 0usize;
        for level in &mut chain.levels[..self.mip_count as usize] {
            let packed = width as usize * format.bytes();
            let stride = if self.pitch == 0 {
                packed
            } else {
                self.pitch as usize
            };
            if stride < packed {
                return None;
            }
            let source_end = source_start.checked_add(stride.checked_mul(height as usize)?)?;
            let offset = chain.upload_bytes.next_multiple_of(512);
            let row_texels = (width as usize).next_multiple_of(64);
            chain.upload_bytes = offset + row_texels * 4 * height as usize;
            if source_end > source_bytes || chain.upload_bytes > capacity {
                return None;
            }
            *level = Level {
                extent: Extent {
                    width,
                    height,
                    offset_bytes: offset as u32,
                },
                source_start,
                source_end,
                row_texels,
            };
            chain.count += 1;
            source_start = source_end;
            if width == 1 && height == 1 {
                break;
            }
            width = (width / 2).max(1);
            height = (height / 2).max(1);
        }
        (source_start == source_bytes).then_some(chain)
    }
}

impl Chain {
    fn stage(
        &self,
        source: &Source,
        bytes: &[u8],
        destination: &mut [Texel],
        extents: &mut [Extent; MAX_MIPS],
    ) {
        for (level, extent) in self.levels[..self.count].iter().zip(extents) {
            *extent = level.extent;
            let start = extent.offset_bytes as usize / 4;
            let end = start + level.row_texels * extent.height as usize;
            self.format.decode(
                source,
                level,
                &bytes[level.source_start..level.source_end],
                &mut destination[start..end],
            );
        }
    }
}
