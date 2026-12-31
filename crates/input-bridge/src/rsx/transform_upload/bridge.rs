use super::{CONSTANT_WORDS, PROGRAM_WORDS, REGISTERS, TransformState, WINDOW};

/// The FIFO adapter supplies a single mapped big-endian packet and exclusive,
/// disjoint SDK arrays for the duration of this call. No pointer is retained.
#[unsafe(no_mangle)]
unsafe extern "C" fn band_upload_transform(
    method: u32,
    source: *const [u8; 4],
    count: u32,
    registers: &mut [u32; REGISTERS],
    writes: &mut [u32; REGISTERS],
    program: &mut [u32; PROGRAM_WORDS],
    constants: &mut [u32; CONSTANT_WORDS],
) -> bool {
    if source.is_null() || count == 0 || count as usize > WINDOW + 1 {
        return false;
    }
    // SAFETY: The adapter checks the complete packet against a mapped IO
    // page. Byte arrays need no alignment and the FIFO owns the source.
    let words = unsafe { std::slice::from_raw_parts(source, count as usize) };
    TransformState {
        registers,
        writes,
        program,
        constants,
    }
    .upload(method, words)
}
