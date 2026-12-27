use super::*;

#[test]
fn selects_only_indexed_vertex_constants_for_the_optional_compiler() {
    for (source, expected) in [
        ("vp_c[(93u + a0.w) & 511u]", true),
        ("vp_c[(7u + a1.x) & 511u]", true),
        ("vp_c[93]", false),
        ("vp_c[(93u + a0.x)", false),
        ("vp_c[(4u + 2u) & 511u]", false),
    ] {
        // SAFETY: The string lives for the entire call.
        assert_eq!(
            unsafe { band_indexed_vertex(source.as_ptr(), source.len()) },
            expected
        );
    }
    // SAFETY: Null and invalid lengths are rejected before dereferencing.
    unsafe {
        assert!(!band_indexed_vertex(ptr::null(), 1));
        assert!(!band_indexed_vertex(b"x".as_ptr(), 256 * 1024));
    }
}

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

#[test]
fn pixel_locals_keep_partial_writes_bank_defaults_and_neighboring_identifiers() {
    let body = "    r[0].x = h[47].y; h[0] = r[0]; return r[0] + color[1] + other_h[0];\n}";
    let source = format!("void main() {{\n{}{body}", pixel_registers::REGISTER_SETUP);
    let specialized = pixel_registers::specialize(&source).unwrap();
    assert_eq!(
        specialized,
        concat!(
            "void main() {\n",
            "    float4 band_reg_r0 = (float4)0;\n",
            "    float4 band_reg_h47 = (float4)0;\n",
            "    float4 band_reg_h0 = (float4)0;\n",
            "    band_reg_r0.x = band_reg_h47.y; band_reg_h0 = band_reg_r0; ",
            "return band_reg_r0 + color[1] + other_h[0];\n}"
        )
    );
}

#[test]
fn unknown_or_indirect_pixel_registers_preserve_the_original_compile_path() {
    assert!(pixel_registers::specialize("float4 r[48];").is_none());
    for expression in [
        "r[index]",
        "h[48]",
        "r[00]",
        "h[-1]",
        "h [2]",
        "r[",
        "r",
        "band_reg_h0",
        "h[0]\0",
    ] {
        let source = format!("{}r[1] = {expression};", pixel_registers::REGISTER_SETUP);
        assert!(
            pixel_registers::specialize(&source).is_none(),
            "{expression}"
        );
    }
}

#[test]
fn the_pixel_compiler_borrows_only_specialized_bytes_and_returns_the_blob_to_the_caller() {
    extern "C" fn compile(source: *const u8, length: usize) -> *mut c_void {
        // SAFETY: the bridge lends this buffer only for this call.
        let bytes = unsafe { std::slice::from_raw_parts(source, length) };
        if bytes == b"    float4 band_reg_r2 = (float4)0;\nreturn band_reg_r2;" {
            return ptr::dangling_mut();
        }
        ptr::null_mut()
    }
    let source = format!("{}return r[2];", pixel_registers::REGISTER_SETUP);
    // SAFETY: the valid source lives through the callback. Null and excessive
    // lengths are rejected by the bridge before constructing a slice.
    unsafe {
        assert!(band_compile_pixel_locals(ptr::null(), 1, compile).is_null());
        assert!(band_compile_pixel_locals(source.as_ptr(), 0, compile).is_null());
        assert!(band_compile_pixel_locals(source.as_ptr(), 256 * 1024, compile).is_null());
        assert_eq!(
            band_compile_pixel_locals(source.as_ptr(), source.len(), compile),
            ptr::dangling_mut()
        );
    }
}
