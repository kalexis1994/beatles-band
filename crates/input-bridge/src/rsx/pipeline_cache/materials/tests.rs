use super::*;
use package::{Program, SIGNATURE};
use std::sync::atomic::{AtomicUsize, Ordering};

fn fixture() -> Vec<u8> {
    let mut bytes = SIGNATURE.to_vec();
    bytes.extend(1u32.to_le_bytes());
    bytes.extend(8u32.to_le_bytes());
    bytes.extend(b"standard");
    bytes.extend(1u32.to_le_bytes());
    bytes.extend(42u64.to_le_bytes());
    for stage in [0, 1] {
        bytes.extend(48u32.to_le_bytes());
        let mut header = [0u8; 32];
        header[..3].copy_from_slice(b"CGB");
        header[9..12].copy_from_slice(&[16, stage, 3]);
        header[26..28].copy_from_slice(&0x844eu16.to_be_bytes());
        bytes.extend(header);
        bytes.extend(0..16);
    }
    bytes
}

#[test]
fn parses_both_stages_without_consuming_the_next_resource() {
    let mut bytes = fixture();
    bytes.extend(b"unrelated");
    let entries = package::parse(&bytes).unwrap();
    assert_eq!(entries.len(), 1);
    let material = &entries[0];
    assert_eq!((material.family, material.variation), ("standard", 42));
    assert!(matches!(material.vertex,Program::Vertex(code) if code.len()==16));
    assert!(matches!(material.pixel,Program::Pixel{control:0x844e,code} if code[15]==15));
}

#[test]
fn malformed_records_never_publish_a_partial_material() {
    let bytes = fixture();
    for end in 0..bytes.len() {
        assert!(package::parse(&bytes[..end]).is_none());
    }
    for index in [4, 11, 15, 16, 27, 39, 40, 49, 50, 51, 91, 102] {
        let mut bad = bytes.clone();
        bad[index] = 255;
        assert!(package::parse(&bad).is_none(), "offset {index}");
    }
}

#[test]
fn signatures_split_across_reads_are_found_exactly_once() -> io::Result<()> {
    let mut bytes = vec![42u8; 5];
    bytes.extend(SIGNATURE);
    bytes.extend(SIGNATURE);
    for chunk in 1..=32 {
        let mut read = 0;
        assert_eq!(
            disc::offsets(bytes.as_slice(), chunk, |size| read += size)?,
            [5, 13]
        );
        assert_eq!(read, bytes.len());
    }
    assert!(disc::offsets(SIGNATURE.repeat(33).as_slice(), 17, |_| {}).is_err());
    Ok(())
}

#[allow(unsafe_code)]
extern "C" fn translate(
    vertex: bool,
    control: u32,
    _cube_mask: u32,
    _alpha_func: u32,
    code: *const u8,
    length: u32,
    output: *mut u8,
    capacity: u32,
) -> i32 {
    if length != 16 || capacity < 2 {
        return 0;
    }
    // SAFETY: the synthetic translation receives a checked 16-byte program
    // and a separate output buffer with at least two writable bytes.
    unsafe {
        if (vertex && (control != 0 || *code != 3))
            || (!vertex && (control != 0x844e || *code != 0))
        {
            return 0;
        }
        output.write(if vertex { b'V' } else { b'P' });
        output.add(1).write(0);
    }
    if vertex { 2 } else { 1 }
}

#[test]
fn duplicate_materials_share_stages_and_shader_model() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    extern "C" fn compile(
        vertex: bool,
        dxil: bool,
        _source: *const u8,
        length: u32,
        hash: &mut u64,
    ) -> i32 {
        if !dxil || length != 1 {
            return 0;
        }
        *hash = u64::from(vertex);
        CALLS.fetch_add(1, Ordering::Relaxed);
        2
    }
    let bytes = fixture();
    let materials = (0..3).flat_map(|_| package::parse(&bytes).unwrap());
    let stages = stages::Stages::translate(materials, translate, false, |_| {});
    let result = stages.compile(compile, |_, _| {});
    assert_eq!(
        (stages.variants, stages.families, stages.rejected),
        (1, 1, 0)
    );
    assert_eq!(
        (result.compiled, result.failed, result.files.len()),
        (2, 0, 2)
    );
    assert_eq!(CALLS.load(Ordering::Relaxed), 2);
}

#[test]
fn completion_requires_matching_build_disc_and_bytecode() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("material-test-{}", std::process::id()));
    fs::create_dir_all(&root)?;
    let index = root.join("materials.index");
    let shader = root.join("V_1.bin");
    fs::write(root.join("new.ark"), fixture())?;
    fs::write(&shader, b"valid")?;
    let wanted = HashSet::from(["V_1.bin".into()]);
    Index::save(
        &index,
        &root,
        11,
        disc::parts(&root)?,
        wanted,
        Default::default(),
    )?;
    let parts = disc::parts(&root)?;
    assert!(Index::current(&index, &root, 11, &parts).is_some());
    assert!(Index::current(&index, &root, 12, &parts).is_none());
    fs::write(root.join("other.bin"), b"unrelated")?;
    assert!(Index::current(&index, &root, 11, &parts).is_some());
    fs::write(root.join("added.ark"), fixture())?;
    assert!(Index::current(&index, &root, 11, &disc::parts(&root)?).is_none());
    fs::write(&shader, b"bad")?;
    assert!(Index::current(&index, &root, 11, &parts).is_none());
    fs::remove_file(shader)?;
    assert!(Index::current(&index, &root, 11, &parts).is_none());
    fs::write(&index, b"bad")?;
    assert!(Index::current(&index, &root, 11, &parts).is_none());
    fs::remove_dir_all(root)
}
