use super::*;

const SCENE: Surface = Surface {
    serial: 9,
    offset: 0x10000,
    pitch: 8192,
    width: 1920,
    height: 1080,
};

#[test]
fn all_four_tiles_read_the_rendered_scene_instead_of_the_empty_overlapping_view() {
    let empty = Surface {
        serial: 0,
        offset: 0,
        ..SCENE
    };
    for (y, height) in [(0, 1024), (1024, 56)] {
        for (x, width) in [(0, 1024), (1024, 896)] {
            let tile = CopyRect {
                address: SCENE.offset + y * SCENE.pitch + x * 4,
                pitch: SCENE.pitch,
                width,
                height,
            };
            assert_eq!(tile.select(&[empty, SCENE], true), View { slot: 1, x, y });
            assert_eq!(tile.select(&[SCENE, empty], true), View { slot: 0, x, y });
        }
    }
}

#[test]
fn reads_follow_writes_and_destinations_prefer_their_own_base() {
    let other = Surface {
        serial: 11,
        offset: 0,
        ..SCENE
    };
    let rect = CopyRect {
        address: SCENE.offset,
        pitch: 8192,
        width: 64,
        height: 32,
    };
    assert_eq!(
        rect.select(&[SCENE, other], true),
        View {
            slot: 1,
            x: 0,
            y: 8
        }
    );
    assert_eq!(rect.select(&[SCENE, other], false).slot, 0);
    let new = Surface {
        serial: 0,
        pitch: 0,
        width: 2048,
        ..SCENE
    };
    assert_eq!(rect.select(&[new], true), MISSING);
    assert_eq!(rect.select(&[new], false).slot, 0);
}

#[test]
fn transfers_cannot_wrap_the_guest_address_space() {
    let surface = Surface {
        offset: u32::MAX - 3,
        ..SCENE
    };
    let rect = CopyRect {
        address: surface.offset,
        pitch: surface.pitch,
        width: 1,
        height: 1,
    };
    assert_eq!(rect.select(&[surface], true).slot, 0);
    assert_eq!(
        CopyRect { width: 2, ..rect }.select(&[surface], true),
        MISSING
    );
}

#[test]
fn incompatible_or_out_of_bounds_copies_are_rejected() {
    assert_eq!((size_of::<Surface>(), size_of::<View>()), (24, 12));
    let rect = CopyRect {
        address: SCENE.offset,
        pitch: 8192,
        width: 1920,
        height: 1080,
    };
    for invalid in [
        CopyRect { pitch: 0, ..rect },
        CopyRect {
            pitch: 7680,
            ..rect
        },
        CopyRect {
            address: SCENE.offset - 1,
            ..rect
        },
        CopyRect {
            address: SCENE.offset + 1,
            ..rect
        },
        CopyRect {
            address: SCENE.offset + 4,
            ..rect
        },
        CopyRect {
            height: u32::MAX,
            ..rect
        },
    ] {
        assert_eq!(invalid.select(&[SCENE], true), MISSING);
    }
    // SAFETY: the invalid count and null address are rejected before access.
    unsafe {
        assert_eq!(band_select_view(&SCENE, 65, 0, 4, 1, 1, 1), MISSING);
        assert_eq!(
            band_select_view(std::ptr::null(), 1, 0, 4, 1, 1, 1),
            MISSING
        );
    }
}
