//! A common stage stream packs positions, half UVs, 11/11/10 vectors and
//! either a color or skinning fields into 36 bytes. Decode a complete vertex
//! while its cache line is hot. Unsupported layouts stay on the SDK path.
mod resident;
mod snapshots;
use super::VertexRef;
use std::mem::MaybeUninit;

type Record = [u8; 36];
type Attribute = [f32; 4];

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Field {
    offset: u32,
    format: u32,
    components: u32,
}

const POSITION: u32 = 1;
const WEIGHTS: u32 = 1 << 1;
const NORMAL: u32 = 1 << 2;
const COLOR: u32 = 1 << 3;
const JOINTS: u32 = 1 << 7;
const UV: u32 = 1 << 8;
const TANGENT: u32 = 1 << 14;

fn matches_stream(mask: u32, fields: &[Field; 16]) -> bool {
    for (attr, offset, format, components) in [
        (0, 0, 2, 3),
        (1, 24, 6, 1),
        (2, 16, 6, 1),
        (3, 24, 4, 4),
        (7, 28, 5, 4),
        (8, 12, 3, 2),
        (14, 20, 6, 1),
    ] {
        let field = fields[attr];
        if mask & (1 << attr) != 0
            && (field.offset, field.format, field.components) != (offset, format, components)
        {
            return false;
        }
    }
    true
}

fn half(bits: u16) -> f32 {
    // The SDK flushes half subnormals to signed zero and keeps NaN payloads.
    let bits = u32::from(bits);
    let sign = (bits & 0x8000) << 16;
    let magnitude = (bits & 0x7fff) << 13;
    f32::from_bits(
        sign | match bits & 0x7c00 {
            0 => 0,
            0x7c00 => 0x7f80_0000 | magnitude,
            _ => magnitude + (112 << 23),
        },
    )
}

fn vector(word: u32) -> Attribute {
    let x = (word << 21) as i32 >> 21;
    let y = (word << 10) as i32 >> 21;
    let z = word as i32 >> 22;
    [x as f32 / 1023.0, y as f32 / 1023.0, z as f32 / 511.0, 1.0]
}

fn unpack<const MASK: u32>(
    source: &[Record],
    first: u32,
    refs: &[VertexRef],
    output: &mut [MaybeUninit<Attribute>],
) -> bool {
    let width = MASK.count_ones() as usize;
    if refs.len().checked_mul(width) != Some(output.len()) {
        return false;
    }
    for (reference, vertex) in refs.iter().zip(output.chunks_exact_mut(width)) {
        let index = reference.index.wrapping_add(reference.base) & 0x000f_ffff;
        let Some(bytes) = source.get(index.wrapping_sub(first) as usize) else {
            return false;
        };
        let word =
            |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        let short = |i: usize| u16::from_be_bytes([bytes[i], bytes[i + 1]]);
        let mut slots = vertex.iter_mut();
        let mut write = |value| {
            if let Some(slot) = slots.next() {
                slot.write(value);
            }
        };
        write([
            f32::from_bits(word(0)),
            f32::from_bits(word(4)),
            f32::from_bits(word(8)),
            1.0,
        ]);
        if MASK & WEIGHTS != 0 {
            write(vector(word(24)));
        }
        if MASK & NORMAL != 0 {
            write(vector(word(16)));
        }
        if MASK & COLOR != 0 {
            write([24, 25, 26, 27].map(|i| f32::from(bytes[i]) / 255.0));
        }
        if MASK & JOINTS != 0 {
            write([28, 30, 32, 34].map(|i| f32::from(short(i) as i16)));
        }
        if MASK & UV != 0 {
            write([half(short(12)), half(short(14)), 0.0, 1.0]);
        }
        if MASK & TANGENT != 0 {
            write(vector(word(20)));
        }
    }
    true
}

/// # Safety
/// The SDK provides a contiguous readable mapping of `records` complete
/// vertices, `count` references and a separate output allocation for the
/// compact layout. False requires the caller to rewrite the entire output.
/// An optional renderer cache and range lend exclusive access for this call.
/// A resident hit returns a range above the allocation boundary without filling CPU output.
/// The caller must upload a new range immediately and rewind the cache
/// before reusing any part of the vertex buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_unpack_vertices(
    fields: &[Field; 16],
    mask: u32,
    first: u32,
    source: *const Record,
    records: u32,
    refs: *const VertexRef,
    count: u32,
    output: *mut MaybeUninit<Attribute>,
    cache: Option<&mut resident::ResidentMeshes>,
    range: Option<&mut resident::VertexRange>,
) -> bool {
    if source.is_null()
        || refs.is_null()
        || !refs.is_aligned()
        || output.is_null()
        || !output.is_aligned()
        || records == 0
        || records > 1 << 20
        || count == 0
        || count > 1 << 20
        || mask > u32::from(u16::MAX)
        || !matches_stream(mask, fields)
    {
        return false;
    }
    // SAFETY: the renderer validates the complete mapping and compact
    // stride. The capped counts fit slice limits on both 32 and 64 bits.
    let (source, refs, output) = unsafe {
        (
            std::slice::from_raw_parts(source, records as usize),
            std::slice::from_raw_parts(refs, count as usize),
            std::slice::from_raw_parts_mut(output, count as usize * mask.count_ones() as usize),
        )
    };
    const SKIN: u32 = POSITION | WEIGHTS | JOINTS;
    const LIT: u32 = POSITION | NORMAL;
    macro_rules! layouts {
        ($($layout:expr),+) => { $(if mask == $layout {
            if let (Some(cache), Some(range)) = (cache, range) {
                return cache.prepare::<{ $layout }>(source, first, refs, output, range);
            }
            return snapshots::unpack_cached::<{ $layout }>(source,first,refs,output);
        })+ };
    }
    layouts!(
        SKIN | NORMAL | UV | TANGENT,
        SKIN | NORMAL | UV,
        SKIN | UV,
        SKIN | NORMAL,
        LIT | UV | COLOR | TANGENT,
        LIT | UV | COLOR,
        LIT | COLOR,
        LIT | UV,
        POSITION | UV,
        POSITION | COLOR | UV
    );
    false
}

#[cfg(test)]
mod tests;
