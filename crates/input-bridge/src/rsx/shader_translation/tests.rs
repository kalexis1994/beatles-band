use super::*;

extern "C" fn translate(
    _: &Options,
    _: *const u8,
    _: u32,
    output: *mut c_char,
    capacity: u32,
    count: &mut u32,
) -> i32 {
    if capacity < 5 {
        return -1;
    }
    *count = 3;
    // SAFETY: the test caller provides at least five writable bytes here.
    unsafe { ptr::copy_nonoverlapping(c"test".as_ptr(), output, 5) };
    12
}

#[test]
fn edits_never_leak_between_draws_and_all_translation_inputs_must_match() {
    assert_eq!(size_of::<Options>(), 20);
    let mut cache = Translations::default();
    let mut bytes = [0; 5];
    let mut constants = 0;
    let options = Options {
        stage: 0,
        control: 0,
        texture_mask: 0,
        branch_base: 0,
        branch_bits: 0,
    };
    let mut run = |key, code: &[u8], capacity| {
        bytes[0] = 42;
        constants = 0;
        // SAFETY: all buffers live through the call and capacity is at most five.
        let result = unsafe {
            band_translate_stage(
                Some(&mut cache),
                &key,
                code.as_ptr(),
                code.len() as u32,
                bytes.as_mut_ptr(),
                capacity,
                &mut constants,
                translate,
            )
        };
        (result, bytes[0], constants)
    };
    assert_eq!(run(options, b"first", 4).0, -1);
    assert_eq!(run(options, b"first", 5), (12, 116, 3));
    assert_eq!(run(options, b"first", 5), (12, 116, 3));
    assert_eq!(run(options, b"first", 4).0, -1);
    for variant in [
        Options {
            stage: 1,
            ..options
        },
        Options {
            control: 1,
            ..options
        },
        Options {
            texture_mask: 1,
            ..options
        },
        Options {
            branch_base: 1,
            ..options
        },
        Options {
            branch_bits: 1,
            ..options
        },
    ] {
        assert_eq!(run(variant, b"first", 5).0, 12);
    }
    assert_eq!(run(options, b"other", 5).0, 12);
    assert_eq!(cache.hits, 1);
    assert_eq!(cache.count, 7);
}
