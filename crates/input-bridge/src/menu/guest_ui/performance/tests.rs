use super::*;

fn set(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
}

fn fixture() -> Vec<u8> {
    let mut bytes = vec![0; 1024];
    set(&mut bytes, 0, 64);
    set(&mut bytes, 64, 0xab92c8);
    set(&mut bytes, 64 + 40, 128);
    set(&mut bytes, 128, 0xab9324);
    for (i, value) in [320, 328, 336, 384, 388, 400].into_iter().enumerate() {
        set(&mut bytes, 128 + 68 + i * 4, value);
    }
    set(&mut bytes, 320, 512);
    set(&mut bytes, 324, 576);
    bytes[512..517].copy_from_slice(b"first");
    bytes[576..584].copy_from_slice(b"second_2");
    bytes[704..721].copy_from_slice(b"qp_seldiff_screen");
    bytes[768..779].copy_from_slice(b"game_screen");
    bytes
}

fn stage(bytes: &[u8], table: u32, name: u32) -> Option<Stage> {
    let read = reader(bytes);
    let mut screen = [0; 52];
    set(&mut screen, 0, table);
    set(&mut screen, 24, name);
    observe(&Memory(&read), &screen)
}

fn reader(bytes: &[u8]) -> impl Fn(u32, &mut [u8]) -> bool + '_ {
    move |address, output: &mut [u8]| {
        let offset = match address {
            PERFORMER_HOOK => 0,
            super::super::BAND_UI => 832,
            _ => address as usize,
        };
        let Some(slice) = bytes.get(offset..offset + output.len()) else {
            return false;
        };
        output.copy_from_slice(slice);
        true
    }
}

#[test]
fn only_a_forward_transition_with_the_same_song_starts_pipeline_work() {
    let mut bytes = fixture();
    let song = stage(&bytes, QUICKPLAY_DIFFICULTY, 704)
        .unwrap()
        .song()
        .unwrap();
    let transition = |bytes: &[u8]| leaving_difficulty(&Memory(&reader(bytes)), song);
    set(&mut bytes, 832, super::super::BAND_UI_VTABLE);
    assert_eq!(transition(&bytes), Stage::Idle);
    set(&mut bytes, 836, 1);
    assert_eq!(transition(&bytes), Stage::Loading(song));
    set(&mut bytes, 840, 0x0100_0000);
    assert_eq!(transition(&bytes), Stage::Idle);
    set(&mut bytes, 840, 0);
    set(&mut bytes, 128 + 84, 384);
    assert_eq!(transition(&bytes), Stage::Idle);
}

#[test]
fn current_entry_follows_completed_songs_from_difficulty_into_play() {
    let mut bytes = fixture();
    let Some(Stage::Selected(song)) = stage(&bytes, QUICKPLAY_DIFFICULTY, 704) else {
        panic!()
    };
    assert_eq!(song.name(), "second_2");
    assert_eq!(stage(&bytes, 0xac3998, 768), Some(Stage::Playing(song)));
    assert_eq!(stage(&bytes, 0xab0000, 704), Some(Stage::Idle));
    set(&mut bytes, 128 + 84, 384);
    assert_eq!(
        stage(&bytes, QUICKPLAY_DIFFICULTY, 704)
            .unwrap()
            .song()
            .unwrap()
            .name(),
        "first"
    );
}

#[test]
fn invalid_owners_indices_and_symbols_never_select_a_cache_directory() {
    for (offset, value) in [
        (64, 0),
        (128, 0),
        (196, 323),
        (200, 300),
        (204, 320),
        (212, 392),
        (212, 386),
        (324, u32::MAX),
    ] {
        let mut bytes = fixture();
        set(&mut bytes, offset, value);
        assert_eq!(stage(&bytes, QUICKPLAY_DIFFICULTY, 704), Some(Stage::Idle));
    }
    assert!(Song::parse([b'a'; 64]).is_none());
    for symbol in ["", "..", "any", "random", "bad/path", "a\\b", "x:y"] {
        let mut bytes = [0; 64];
        bytes[..symbol.len()].copy_from_slice(symbol.as_bytes());
        assert!(Song::parse(bytes).is_none());
    }
}
