//! Cache individual RSX translations before draw-specific HLSL edits. The
//! same program can occur in many pipelines with different fixed state.
mod pixel_registers;
mod vertex_program;

use std::{
    collections::HashMap,
    ffi::{c_char, c_void},
    ptr,
};

type CompilePixel = extern "C" fn(*const u8, usize) -> *mut c_void;

/// Indexed constant accesses dominate cold compilation for skinned meshes.
/// Other programs keep the existing compiler and cache path.
///
/// # Safety
/// The renderer lends the translated vertex source for this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_indexed_vertex(source: *const u8, length: usize) -> bool {
    if source.is_null() || !(1..256 * 1024).contains(&length) {
        return false;
    }
    // SAFETY: No reference survives this call and the byte count is bounded.
    let bytes = unsafe { std::slice::from_raw_parts(source, length) };
    std::str::from_utf8(bytes).is_ok_and(|shader| {
        shader.split("vp_c[(").skip(1).any(|access| {
            access.split_once(']').is_some_and(|(index, _)| {
                index.ends_with(") & 511u")
                    && (index.contains(" + a0.") || index.contains(" + a1."))
            })
        })
    })
}

/// Return the compiler's owned blob unchanged or null to request the SDK fallback.
///
/// # Safety
/// The renderer supplies a readable source of the given length. The compiler
/// borrows the specialized bytes only during the call and accepts a byte count
/// without requiring a trailing NUL. Rust never dereferences the returned blob.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_compile_pixel_locals(
    source: *const u8,
    length: usize,
    compile: CompilePixel,
) -> *mut c_void {
    if source.is_null() || length == 0 || length >= 256 * 1024 {
        return ptr::null_mut();
    }
    // SAFETY: the caller owns the bounded source for the duration of this call.
    let bytes = unsafe { std::slice::from_raw_parts(source, length) };
    let Some(locals) = std::str::from_utf8(bytes)
        .ok()
        .and_then(pixel_registers::specialize)
    else {
        return ptr::null_mut();
    };
    compile(locals.as_ptr(), locals.len())
}

const MAX_TRANSLATIONS: usize = 512;
const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_PROGRAM_BYTES: usize = 64 * 1024;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Options {
    stage: u32,
    control: u32,
    texture_mask: u32,
    branch_base: u32,
    branch_bits: u32,
}

struct Translation {
    source: Vec<u8>,
    instructions: i32,
    constants: u32,
}

#[derive(Default)]
pub struct Translations {
    vertex_programs: vertex_program::Programs,
    stages: HashMap<Options, HashMap<Vec<u8>, Translation>>,
    bytes: usize,
    count: usize,
    hits: usize,
}

impl Translations {
    fn record(&mut self, options: Options, program: &[u8], translation: Translation) {
        let size = program.len() + translation.source.len();
        if self.count >= MAX_TRANSLATIONS || size > MAX_BYTES - self.bytes {
            return;
        }
        self.stages
            .entry(options)
            .or_default()
            .insert(program.to_owned(), translation);
        self.bytes += size;
        self.count += 1;
    }
}

type Translate = extern "C" fn(&Options, *const u8, u32, *mut c_char, u32, &mut u32) -> i32;

#[unsafe(no_mangle)]
pub extern "C" fn band_open_translations() -> *mut Translations {
    if std::env::var_os("BAND_NO_STAGE_CACHE").is_some() {
        return ptr::null_mut();
    }
    Box::into_raw(Box::<Translations>::default())
}

/// # Safety
/// The renderer owns the session exclusively. The input remains readable,
/// and the SDK writes a terminated string to a separate output on success.
/// The translator must not reenter the cache or retain borrowed memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_translate_stage(
    session: Option<&mut Translations>,
    options: &Options,
    code: *const u8,
    size: u32,
    output: *mut c_char,
    capacity: u32,
    constants: &mut u32,
    translate: Translate,
) -> i32 {
    if output.is_null() || code.is_null() || size == 0 || capacity == 0 {
        return -1;
    }
    let Some(session) = session.filter(|_| size as usize <= MAX_PROGRAM_BYTES) else {
        return translate(options, code, size, output, capacity, constants);
    };
    // SAFETY: bounded program borrowed from the translator's caller.
    let program = unsafe { std::slice::from_raw_parts(code, size as usize) };
    if let Some(hit) = session
        .stages
        .get(options)
        .and_then(|entries| entries.get(program))
    {
        if hit.source.len() > capacity as usize {
            return -1;
        }
        // SAFETY: the output is writable and disjoint from the owned copy.
        unsafe { ptr::copy_nonoverlapping(hit.source.as_ptr(), output.cast(), hit.source.len()) };
        *constants = hit.constants;
        session.hits += 1;
        return hit.instructions;
    }
    let instructions = translate(options, code, size, output, capacity, constants);
    if instructions > 0 {
        // SAFETY: a successful translator provides a terminated string.
        let source = unsafe { std::ffi::CStr::from_ptr(output) }.to_bytes_with_nul();
        if source.len() <= capacity as usize {
            session.record(
                *options,
                program,
                Translation {
                    source: source.to_vec(),
                    instructions,
                    constants: *constants,
                },
            );
        }
    }
    instructions
}

/// # Safety
/// Return the unique renderer session once after the final translation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_close_translations(session: *mut Translations) {
    if !session.is_null() {
        // SAFETY: paired with band_open_translations.
        let session = unsafe { Box::from_raw(session) };
        eprintln!(
            "[translations] recorded={} reused={}",
            session.count, session.hits
        );
    }
}

#[cfg(test)]
mod tests;
