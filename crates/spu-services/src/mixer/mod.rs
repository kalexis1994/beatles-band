mod frame;

use frame::Frame;
use std::{cell::RefCell, collections::VecDeque};
use symphonia_bundle_mp3::MpaDecoder;
use symphonia_core::{
    audio::{AudioBufferRef, Signal},
    codecs::{CODEC_TYPE_MP3, CodecParameters, Decoder, DecoderOptions},
    formats::Packet,
};

const CHANNEL_STRIDE: usize = 4096;
const CHANNELS: usize = 2;
const MAX_STREAMS: usize = 64;

struct Stream {
    decoder: MpaDecoder,
    rate: usize,
    channels: usize,
}

impl Stream {
    fn new(frame: Frame) -> Option<Self> {
        let mut params = CodecParameters::new();
        params.for_codec(CODEC_TYPE_MP3);
        let decoder = MpaDecoder::try_new(&params, &DecoderOptions::default()).ok()?;
        Some(Self {
            decoder,
            rate: frame.rate,
            channels: frame.channels,
        })
    }

    fn decode(&mut self, frame: Frame, bytes: &[u8], output: &mut [u8]) -> Option<usize> {
        let packet = Packet::new_from_slice(0, 0, frame.samples as u64, bytes.get(..frame.len)?);
        let AudioBufferRef::F32(pcm) = self.decoder.decode(&packet).ok()? else {
            return None;
        };
        if pcm.spec().channels.count() != frame.channels || pcm.frames() != frame.samples {
            return None;
        }
        output.fill(0);
        for channel in 0..frame.channels {
            let dest = output
                .get_mut(channel * CHANNEL_STRIDE..channel * CHANNEL_STRIDE + frame.samples * 2)?;
            for (&sample, word) in pcm.chan(channel).iter().zip(dest.as_chunks_mut::<2>().0) {
                let value = (sample * 32768.).round() as i16;
                word.copy_from_slice(&value.to_be_bytes());
            }
        }
        Some(pcm.frames() * 2)
    }
}

thread_local! {
    // Keep the bit reservoir and synthesis history per DMA destination.
    static STREAMS: RefCell<VecDeque<(u32, Box<Stream>)>> = const { RefCell::new(VecDeque::new()) };
}

fn decode(key: u32, reset: bool, input: &[u8], output: &mut [u8]) -> u32 {
    STREAMS
        .with_borrow_mut(|streams| {
            let previous = streams
                .iter()
                .position(|(id, _)| *id == key)
                .and_then(|index| streams.remove(index));
            let frame = Frame::parse(input)?;
            let mut stream = match previous {
                Some((_, state))
                    if !reset && state.rate == frame.rate && state.channels == frame.channels =>
                {
                    state
                }
                _ => Box::new(Stream::new(frame)?),
            };
            let produced = stream.decode(frame, input, output).unwrap_or_default();
            if streams.len() == MAX_STREAMS {
                streams.pop_back();
            }
            streams.push_front((key, stream));
            Some(((frame.len as u32) << 16) | produced as u32)
        })
        .unwrap_or_default()
}

/// Returns input bytes consumed in the upper half and PCM bytes per channel
/// in the lower half. A zero result signals an invalid or incomplete frame.
///
/// # Safety
/// The caller provides disjoint local-store regions for the duration of the
/// call, with len readable bytes and two writable 4096-byte output planes.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_decode_mp3(
    key: u32,
    reset: bool,
    input: *const u8,
    len: usize,
    output: *mut u8,
) -> u32 {
    if input.is_null() || output.is_null() || !(4..=0x1800).contains(&len) {
        return 0;
    }
    // SAFETY: the C adapter bounds-checks both spans in the SPU local store.
    let (bytes, planes) = unsafe {
        (
            std::slice::from_raw_parts(input, len),
            std::slice::from_raw_parts_mut(output, CHANNEL_STRIDE * CHANNELS),
        )
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        decode(key, reset, bytes, planes)
    }))
    .unwrap_or_default()
}

#[cfg(test)]
mod tests;
