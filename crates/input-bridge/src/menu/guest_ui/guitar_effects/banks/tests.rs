use super::*;

const BANKS: &[u8] = b"sfx/gen\0audio_mixer.milo_ps3\0ingame_bank.milo_ps3\0mic_fx.milo_ps3\0";

#[test]
fn catalog_requires_known_banks_and_exact_file_names() {
    assert_eq!(Catalog::parse(b"sfx/gen\0"), None);
    assert_eq!(Catalog::parse(&BANKS[..BANKS.len() - 1]), None);
    let mut names = BANKS.to_vec();
    names.extend_from_slice(b"custom_guitar_fx.milo_ps3\0BASS_FX.MILO_PS3\0");
    assert_eq!(
        Catalog::parse(&names),
        Some(Catalog {
            guitar: false,
            bass: true,
            microphone: true
        })
    );
}

#[test]
fn read_only_the_used_pool_across_pages() {
    let base = 0x1010_0000u32;
    let mut names = vec![0; 4093];
    names.extend_from_slice(BANKS);
    names.extend_from_slice(b"guitar_fx.milo_ps3\0");
    let read = |limit: u32| {
        let copy = |address: u32, out: &mut [u8]| {
            if address == 0x1000_1000 {
                out[0x28..0x2c].copy_from_slice(&base.to_be_bytes());
                out[0x2c..0x30].copy_from_slice(&limit.to_be_bytes());
                out[0x30..0x34].copy_from_slice(&(base + names.len() as u32).to_be_bytes());
                return true;
            }
            let offset = (address - base) as usize;
            assert!(out.len() <= 4096);
            out.copy_from_slice(&names[offset..offset + out.len()]);
            true
        };
        Catalog::read(&Memory(&copy), 0x1000_1000)
    };
    assert_eq!(read(base + 4096), None);
    assert_eq!(
        read(base + 8192),
        Some(Catalog {
            guitar: true,
            bass: false,
            microphone: true
        })
    );
}

#[test]
fn native_preset_ids_are_distinct_from_script_names_and_other_actions() {
    assert_eq!(
        preset_mask(
            [
                *b"fx_3.trig\0",
                *b"fx_0.trig\0",
                *b"fx_4.trig\0",
                *b"fx_3.trig\0",
                *b"fx_1.trigx"
            ]
            .into_iter()
        ),
        0b1001
    );
}
