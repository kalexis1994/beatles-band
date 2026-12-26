//! The mixer supplies a sliding window rather than a file. Consume exactly
//! one Layer III frame so its own DMA cursor stays aligned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub len: usize,
    pub samples: usize,
    pub channels: usize,
    pub rate: usize,
}

impl Frame {
    pub fn parse(input: &[u8]) -> Option<Self> {
        let &[0xff, flags, format, mode, ..] = input else {
            return None;
        };
        if flags & 0xe6 != 0xe2 {
            return None;
        }
        let divisor = match (flags >> 3) & 3 {
            3 => 1,
            2 => 2,
            0 => 4,
            _ => return None,
        };
        let rates = [44100, 48000, 32000];
        let rate = rates.get(((format >> 2) & 3) as usize)? / divisor;
        let bitrates = if divisor == 1 {
            [
                32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
            ]
        } else {
            [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160]
        };
        let kbps = bitrates.get(usize::from(format >> 4).checked_sub(1)?)?;
        let samples = if divisor == 1 { 1152 } else { 576 };
        let len = samples * 125 * kbps / rate + usize::from(format & 2 != 0);
        let channels = if mode >> 6 == 3 { 1 } else { 2 };
        (input.len() >= len).then_some(Self {
            len,
            samples,
            channels,
            rate,
        })
    }
}
