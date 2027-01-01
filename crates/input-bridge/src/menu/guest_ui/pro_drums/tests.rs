use super::*;
use std::io::Cursor;

fn midi(events: &[u8]) -> Vec<u8> {
    let mut file = b"MThd\0\0\0\x06\0\x01\0\x02\x01\xe0".to_vec();
    let title = b"\x00\xff\x03\x03kit\x00\xff\x2f\x00".to_vec();
    let mut drums = b"\x00\xff\x03\x0aPART DRUMS".to_vec();
    drums.extend_from_slice(events);
    drums.extend_from_slice(&[0, 0xff, 0x2f, 0]);
    for track in [title, drums] {
        file.extend_from_slice(b"MTrk");
        file.extend_from_slice(&(track.len() as u32).to_be_bytes());
        file.extend_from_slice(&track);
    }
    file
}

#[test]
fn markers_apply_to_every_difficulty_and_stop_before_the_release_tick() {
    let file = midi(&[
        10, 0x90, 62, 80, 0, 0x90, 110, 100, 0, 0x90, 111, 90, 1, 0x90, 74, 70, 1, 0x90, 86, 70, 1,
        0x90, 98, 70, 1, 0x90, 110, 0, 1, 0x80, 111, 42,
    ]);
    let mut bytes = vec![0; 1024 * 1024 - 2];
    bytes.extend_from_slice(&file);
    let library = catalog::Catalog::Ready(catalog::scan(&mut Cursor::new(bytes)).unwrap());
    let markers = library.get("kit").unwrap();
    assert!(!markers.tom(0, 9));
    for tick in 10..14 {
        assert!(markers.tom(0, tick));
    }
    assert!(!markers.tom(0, 14));
    assert!(markers.tom(1, 14));
    assert!(!markers.tom(2, 14));
    assert!(!markers.tom(1, 15));
    assert!(library.get("other").is_none());
}

#[test]
fn unmarked_truncated_and_ambiguous_charts_never_enable_pro() {
    for events in [
        &[][..],
        &[1, 0x90, 112, 1],
        &[0, 0x80, 110, 0],
        &[0, 0x90, 110, 127, 1, 0x90, 110, 127, 1, 0x80, 110, 0],
    ] {
        let file = midi(events);
        let library = catalog::Catalog::Ready(catalog::scan(&mut Cursor::new(&file)).unwrap());
        assert!(library.get("kit").is_none());
        assert!(
            catalog::scan(&mut Cursor::new(&file[..file.len() - 2]))
                .unwrap()
                .is_empty()
        );
    }
    let file = midi(&[]);
    assert!(catalog::scan(&mut Cursor::new([file.clone(), file].concat())).is_err());
}

fn fixture(tick: u32, lane_x: f32, owner: u32) -> Vec<u8> {
    let mut bytes = vec![0u8; 0x1250];
    let mut store = |address: usize, value: u32| {
        bytes[address..address + 4].copy_from_slice(&value.to_be_bytes())
    };
    for (addr, word) in [
        (0x100, 0xb0f710),
        (0x10c, 0x100),
        (0x128, owner),
        (0x134, 5),
        (0x170, 0x200),
        (0x17c, 0x600),
        (0x200, 0xad7230),
        (0x294, 1 << 24),
        (0x400, 0x900),
        (0x458, 0xb00),
        (0x45c, 0xc70),
        (0x470, 20f32.to_bits()),
        (0x474, 14f32.to_bits()),
        (0x478, (-1f32).to_bits()),
        (0x47c, 0x700),
        (0x480, 0x728),
        (0x484, 0x728),
        (0x514, 0x100),
        (0x518, 0x100),
        (0x600, 0x200),
        (0x604, 0x128),
        (0x608, 0x800),
        (0x60c, 0x840),
        (0x610, 0x840),
        (0x634, 1),
        (0x708, (-1f32).to_bits()),
        (0x710, lane_x.to_bits()),
        (0x718, (lane_x + 1.).to_bits()),
        (0x800, 0x600),
        (0x804, 0xe00),
        (0x80c, 0xe20),
        (0x810, 0xe20),
        (0x814, 0xe40),
        (0x818, 2),
        (0xe24, 0x80c),
        (0xe2c, 0xe40),
        (0xe30, 0xf00),
        (0xe44, 0xe20),
        (0xe50, 0x1000),
        (0x820, 1f32.to_bits()),
        (0x830, 12 << 16),
        (0x900, 0xb041e8),
        (0xa80, 0.2f32.to_bits()),
        (0xa94, (-0.12f32).to_bits()),
        (0xaa4, (-0.36f32).to_bits()),
        (0xab4, 2.4f32.to_bits()),
        (0xab8, 1f32.to_bits()),
        (0xb00, 0xafc868),
        (0xbe4, 20f32.to_bits()),
        (0xc8c, 0x200),
        (0xe00, 1000f32.to_bits()),
        (0xe04, tick),
    ] {
        store(addr, word);
    }
    for base in [0xf00, 0x1000] {
        for (offset, value) in [
            (0, 0xaef690),
            (4, 1 << 24),
            (0x68, 0x200),
            (0x70, 0xaef770),
            (0x7c, base + 0x70),
            (0x88, base + 0xa0),
            (0x8c, 0x200),
        ] {
            store((base + offset) as usize, value);
        }
    }
    bytes[0xfa0..0xfaf].copy_from_slice(b"drum_yellow.wid");
    bytes[0x10a0..0x10ad].copy_from_slice(b"drum_blue.wid");
    bytes
}

fn view(bytes: &[u8]) -> impl Fn(u32, &mut [u8]) -> bool + '_ {
    move |a: u32, b: &mut [u8]| {
        let a = a as usize;
        let Some(slice) = bytes.get(a..a + b.len()) else {
            return false;
        };
        b.copy_from_slice(slice);
        true
    }
}

fn project(bytes: &[u8]) -> Option<(Targets, Vec<Head>)> {
    let read = view(bytes);
    let (_, markers) =
        markers::Markers::parse(&midi(&[10, 0x90, 110, 1, 10, 0x80, 110, 0])).unwrap();
    let mut visible = Vec::new();
    let projection = track::project(
        &Memory(&read),
        0x40,
        0x100,
        None,
        &markers,
        [true, true, false],
        &mut visible,
    )?;
    Some((projection.targets, visible))
}

fn frame(tick: u32, lane_x: f32, owner: u32) -> Option<(Targets, Vec<Head>)> {
    let bytes = fixture(tick, lane_x, owner);
    let (targets, mut heads) = project(&bytes)?;
    widgets::Visibility::default().sync(&Memory(&view(&bytes)), &mut heads, &|_| true);
    Some((targets, heads))
}

#[test]
fn mixed_chord_keeps_surface_identity_after_track_motion_and_rejects_stale_owners() {
    use DrumSurface::*;
    let (targets, icons) = frame(10, 0., 0x44).unwrap();
    assert_eq!(targets.0, [Some(YellowTom), Some(BlueCymbal), None]);
    assert!(targets.accepts(YellowTom) && targets.accepts(BlueCymbal));
    assert!(!targets.accepts(YellowCymbal) && !targets.accepts(BlueTom));
    assert!(targets.accepts(GreenTom) && targets.accepts(GreenCymbal));
    assert_eq!(icons.len(), 1);
    assert_eq!(icons[0].pad, 2);
    let (moved, shifted) = frame(10, 0.75, 0x44).unwrap();
    assert_eq!(moved.0, targets.0);
    assert_ne!(icons[0].origin, shifted[0].origin);
    assert_eq!(frame(20, 0., 0x44).unwrap().1.len(), 2);
    assert!(frame(10, 0., 0x48).is_none());
}

#[test]
fn shared_phrase_batch_replaces_both_heads_and_restores_only_the_owned_widget() {
    use std::cell::RefCell;
    let mut bytes = fixture(10, 0., 0x44);
    bytes[0xfa0..0xfaf].copy_from_slice(b"drum_star.wid\0\0");
    bytes[0xe2c..0xe30].fill(0);
    bytes[0x814..0x818].copy_from_slice(&0xe20u32.to_be_bytes());
    bytes[0x818..0x81c].copy_from_slice(&1u32.to_be_bytes());
    let (_, mut heads) = project(&bytes).unwrap();
    let mut owned = widgets::Visibility::default();
    let writes = RefCell::new(Vec::new());
    let write = |property: super::super::stage::Property| {
        let (address, value) = property.bytes();
        writes.borrow_mut().push((address, value.to_vec()));
        true
    };
    owned.sync(&Memory(&view(&bytes)), &mut heads, &write);
    assert_eq!(heads.len(), 2);
    assert!(!heads[0].cymbal && heads[1].cymbal);
    assert!(
        heads
            .iter()
            .all(|h| h.widget.finish == widgets::Finish::Phrase)
    );
    assert_eq!(*writes.borrow(), [(0xf04, vec![0])]);
    bytes[0xf04] = 0;
    owned.sync(&Memory(&view(&bytes)), &mut heads, &write);
    assert_eq!(writes.borrow().len(), 1);
    heads.retain(|h| !h.cymbal);
    owned.sync(&Memory(&view(&bytes)), &mut heads, &write);
    assert!(heads.is_empty());
    assert_eq!(*writes.borrow(), [(0xf04, vec![0]), (0xf04, vec![1])]);
}

#[test]
fn unreadable_or_reused_drawables_are_never_hidden_or_restored() {
    let mut bytes = fixture(10, 0., 0x44);
    let (_, mut heads) = project(&bytes).unwrap();
    let mut owned = widgets::Visibility::default();
    owned.sync(&Memory(&view(&bytes)), &mut heads, &|_| false);
    assert!(heads.is_empty() && !owned.active());
    let (_, mut heads) = project(&bytes).unwrap();
    owned.sync(&Memory(&view(&bytes)), &mut heads, &|_| true);
    assert_eq!(heads.len(), 1);
    bytes[0x1004] = 0;
    bytes[0x108c..0x1090].fill(0);
    owned.sync(&Memory(&view(&bytes)), &mut heads, &|_| {
        panic!("stale write")
    });
    assert!(!owned.active() && heads.is_empty());
    assert!(project(&bytes).is_none());
    let mut cycle = fixture(10, 0., 0x44);
    cycle[0xe2c..0xe30].copy_from_slice(&0xe20u32.to_be_bytes());
    assert!(project(&cycle).is_none());
}

#[test]
fn depth_and_coverage_do_not_depend_on_triangle_order() {
    use super::raster::{Tile, Vertex};
    use resvg::tiny_skia::Pixmap;
    let triangle = |depth, color| {
        [[0., 0.], [2., 0.], [0., 2.]].map(|xy| Vertex {
            xy,
            inverse_depth: depth,
            color,
        })
    };
    let front = triangle(2., [255., 144., 0.]);
    let rear = triangle(1., [64., 80., 200.]);
    let render = |triangles: [[Vertex; 3]; 2]| {
        let mut canvas = Pixmap::new(2, 2).unwrap();
        let mut tile = Tile::default();
        tile.begin(&canvas, &front).unwrap();
        for face in triangles {
            tile.triangle(face);
        }
        tile.resolve(&mut canvas, 255);
        canvas.take()
    };
    let pixels = render([front, rear]);
    assert_eq!(pixels, render([rear, front]));
    assert_eq!(&pixels[..4], &[255, 144, 0, 255]);
    assert!((1..255).contains(&pixels[7]));
    assert_eq!(pixels[15], 0);
}

#[test]
fn a_prefetched_disc_stays_hidden_until_it_enters_the_neck() {
    for unit in [0.5, 1., 1.5] {
        assert_eq!(track::fade(15., -1., 14., unit), 0);
        assert_eq!(track::fade(14., -1., 14., unit), 0);
        assert!((1..255).contains(&track::fade(14. - unit, -1., 14., unit)));
        assert_eq!(track::fade(0., -1., 14., unit), 255);
        assert_eq!(track::fade(-1., -1., 14., unit), 0);
    }
}

#[test]
fn a_cymbal_and_a_pad_have_independent_projected_silhouettes() {
    use resvg::tiny_skia::Pixmap;
    let (_, heads) = frame(10, 0., 0x44).unwrap();
    let render = |head: Head| {
        let mut canvas = Pixmap::new(640, 320).unwrap();
        art::draw(&mut canvas, &[head], [810., 380.]);
        canvas.take()
    };
    let disc = render(heads[0]);
    let pad = render(Head {
        cymbal: false,
        ..heads[0]
    });
    assert!(disc.iter().any(|&n| n != 0));
    assert!(pad.iter().any(|&n| n != 0));
    assert_ne!(disc, pad);
    assert!(
        render(Head {
            opacity: 0,
            ..heads[0]
        })
        .iter()
        .all(|&n| n == 0)
    );
}

#[test]
fn beatlemania_changes_the_finish_without_changing_the_hit_silhouette() {
    let (_, heads) = frame(10, 0., 0x44).unwrap();
    let render = |head| {
        let mut canvas = resvg::tiny_skia::Pixmap::new(640, 320).unwrap();
        art::draw(&mut canvas, &[head], [810., 380.]);
        canvas.take()
    };
    for cymbal in [true, false] {
        let mut head = Head { cymbal, ..heads[0] };
        let ordinary = render(head);
        head.widget.finish = widgets::Finish::Phrase;
        let phrase = render(head);
        assert_ne!(ordinary, phrase);
        assert!(
            ordinary
                .chunks_exact(4)
                .zip(phrase.chunks_exact(4))
                .all(|(a, b)| a[3] == b[3])
        );
    }
}
