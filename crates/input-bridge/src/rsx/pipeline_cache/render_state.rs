//! Match the SDK's render_state_t word order. A disabled operation must not
//! inherit a pipeline identity from whichever draw last set its parameters.
//! Keep front winding for two-sided stencil and leave dynamic alpha values
//! intact until the draw has uploaded its own reference.
const ALPHA_TEST: usize = 0;
const ALPHA_COMPARE: usize = 1;
const BLEND: usize = 4;
const BLEND_PARAMETERS: std::ops::Range<usize> = 5..11;
const DEPTH_TEST: usize = 11;
const DEPTH_WRITE: usize = 12;
const DEPTH_COMPARE: usize = 13;
const CULL: usize = 14;
const CULL_FACE: usize = 15;
const STENCIL: usize = 20;
const TWO_SIDED: usize = 21;
const BACK_FACE: usize = 28;

pub(super) fn normalize(words: &mut [u32; 32]) {
    if words[ALPHA_TEST] == 0 {
        words[ALPHA_COMPARE] = 0;
    }
    if words[BLEND] == 0 {
        words[BLEND_PARAMETERS].fill(0);
    }
    if words[DEPTH_TEST] == 0 {
        words[DEPTH_WRITE] = 0;
        words[DEPTH_COMPARE] = 0;
    }
    if words[CULL] == 0 {
        words[CULL_FACE] = 0;
    }
    if words[STENCIL] == 0 {
        words[TWO_SIDED..].fill(0);
    } else if words[TWO_SIDED] == 0 {
        words[BACK_FACE..].fill(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_operations_ignore_stale_registers_on_reentry() {
        let mut clean = [0; 32];
        let mut stale = clean;
        for range in [1..2, 5..11, 12..14, 15..16, 21..32] {
            stale[range].fill(0x1234);
        }
        normalize(&mut clean);
        normalize(&mut stale);
        assert_eq!(clean, stale);
        normalize(&mut stale);
        assert_eq!(clean, stale);
    }

    #[test]
    fn active_operations_keep_both_faces_and_dynamic_payload() {
        let mut words = std::array::from_fn(|index| index as u32 + 1);
        let original = words;
        normalize(&mut words);
        assert_eq!(words, original);
        words[TWO_SIDED] = 0;
        words[CULL] = 0;
        normalize(&mut words);
        assert_eq!(&words[22..28], &original[22..28]);
        assert_eq!(&words[28..], &[0; 4]);
        assert_eq!(&words[16..20], &original[16..20]);
    }
}
