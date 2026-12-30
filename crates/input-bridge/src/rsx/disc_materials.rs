//! Disc shader containers and the translation contract shared by both renderers.
pub(super) mod disc;
pub(super) mod package;
use package::Program;
pub(crate) type Translate = extern "C" fn(bool, u32, u32, u32, *const u8, u32, *mut u8, u32) -> i32;

pub(super) fn translate_program<'a>(
    program: Program<'_>,
    translate: Translate,
    output: &'a mut [u8],
    cube_mask: u32,
    alpha_func: u32,
) -> Option<(&'a [u8], bool)> {
    if output.is_empty() {
        return None;
    }
    let mut native;
    let (vertex, control, code) = match program {
        Program::Vertex(bytes) => {
            native = bytes.to_vec();
            // Vertex words reach the renderer through the command processor.
            for word in native.as_chunks_mut::<4>().0 {
                word.reverse();
            }
            (true, 0, native.as_slice())
        }
        Program::Pixel { code, control } => (false, u32::from(control), code),
    };
    output[0] = 0;
    let status = translate(
        vertex,
        control,
        cube_mask,
        alpha_func,
        code.as_ptr(),
        u32::try_from(code.len()).ok()?,
        output.as_mut_ptr(),
        u32::try_from(output.len()).ok()?,
    );
    if !matches!(status, 1 | 2) {
        return None;
    }
    let length = memchr::memchr(0, output)?;

    (length > 0).then_some((&output[..length], status == 2))
}
