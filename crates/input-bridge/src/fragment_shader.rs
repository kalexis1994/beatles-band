//! Shared buffer contract for the buffered RSX fragment translator.

pub(crate) const SAMPLE: &str = "rsx_tex[0].Sample(rsx_samp[0], ((input.tc0).xyzw).xy)";

pub(crate) fn rewrite(buffer: &mut [u8], edit: impl FnOnce(&str) -> Option<String>) -> bool {
    let Some(end) = buffer.iter().position(|byte| *byte == 0) else {
        return false;
    };
    let Some(source) = std::str::from_utf8(&buffer[..end]).ok().and_then(edit) else {
        return false;
    };
    if source.len() >= buffer.len() {
        return false;
    }
    buffer[..source.len()].copy_from_slice(source.as_bytes());
    buffer[source.len()] = 0;
    true
}
