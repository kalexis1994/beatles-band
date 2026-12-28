//! The guest reuses VRAM addresses across scenes. Verify the BLES00532
//! controller font on every candidate draw, independently of its location.
use std::sync::OnceLock;

const FONT_BYTES: usize = 512 * 512;
const FONT_FINGERPRINT: u64 = 0xa6a350b9934155b4;

fn matches_font(source: &[u8], verified: &OnceLock<Box<[u8]>>, expected: u64) -> bool {
    if let Some(reference) = verified.get() {
        return source == reference.as_ref();
    }
    let fingerprint = source.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    });
    fingerprint == expected && source == verified.get_or_init(|| source.into()).as_ref()
}

/// # Safety
/// The renderer must resolve the entire base mip and lend it for this call.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_controller_profile(source: *const u8, bytes: usize) -> u64 {
    static VERIFIED: OnceLock<Box<[u8]>> = OnceLock::new();
    if source.is_null() || bytes != FONT_BYTES {
        return 0;
    }
    // SAFETY: the backend validated the guest range. The reference never
    // escapes this call. Only the owned copy survives a texture relocation.
    let source = unsafe { std::slice::from_raw_parts(source, bytes) };
    if !matches_font(source, &VERIFIED, FONT_FINGERPRINT) {
        return 0;
    }
    let input = crate::state();
    let sdl_menu = cfg!(target_os = "linux") && input.setup.view().is_none();
    super::legend::profile(&input)
        .unwrap_or_else(|| u64::from(super::shader_profile(input.prompt_device(), sdl_menu)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_recycled_address_does_not_keep_the_font_identity() {
        let verified = OnceLock::new();
        let mut first = *b"hello";
        let expected = 0xa430d84680aabd0b;
        assert!(!matches_font(b"other", &verified, expected));
        assert!(matches_font(&first, &verified, expected));
        first[1] = b'a';
        assert!(!matches_font(&first, &verified, expected));
        assert!(matches_font(b"hello", &verified, expected));
    }
}
