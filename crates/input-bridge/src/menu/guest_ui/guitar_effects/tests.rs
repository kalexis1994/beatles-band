use super::*;
use std::cell::Cell;

fn read_player(user: u32, energy: f32, active: u8, bus: u32) -> Option<Sample> {
    let read = |address: u32, buffer: &mut [u8]| {
        match (address, buffer.len()) {
            (0x22c, 4) => buffer.copy_from_slice(&0x400u32.to_be_bytes()),
            (0x400, 0x1f8) => {
                buffer[..4].copy_from_slice(&0xab5954u32.to_be_bytes());
                buffer[0xc0..0xc4].copy_from_slice(&user.to_be_bytes());
                buffer[0x108..0x10c].copy_from_slice(&energy.to_be_bytes());
                buffer[0x10c] = active;
                buffer[0x1f0..0x1f4].copy_from_slice(&bus.to_be_bytes());
                buffer[0x1f4..].copy_from_slice(&4u32.to_be_bytes());
            }
            (0x700 | 0x740, 0x68) => {
                buffer[0x2b] = 2;
                buffer[0x2c] = 1;
                if address == 0x740 {
                    buffer[0x40..0x44].copy_from_slice(&0x900u32.to_be_bytes());
                }
            }
            _ => return false,
        }
        true
    };
    Sample::read(&Memory(&read), 0x100)
}

#[test]
fn absent_processor_and_unreadable_state_are_distinct() {
    let sample = read_player(0x104, 0.7, 1, 0).unwrap();
    assert!(sample.state.active);
    assert_eq!(sample.state.selector, 4);
    assert_eq!(sample.state.processor, None);
    assert_eq!(
        read_player(0x104, 0.7, 1, 0x700).unwrap().state.processor,
        Some(Processor {
            preset: 2,
            gains: true,
            reverb: false,
            has_directory: false,
        })
    );
    assert!(
        read_player(0x104, 0.7, 1, 0x740)
            .unwrap()
            .state
            .processor
            .unwrap()
            .has_directory
    );
    assert!(read_player(0x104, 0.7, 1, 0x800).is_none());
    assert!(read_player(0x108, 0.7, 1, 0).is_none());
    assert!(read_player(0x104, 0.7, 2, 0).is_none());
    assert!(read_player(0x104, f32::NAN, 1, 0).is_none());
}

#[test]
fn fixture_only_sets_energy_once_on_an_idle_player() {
    let count = Cell::new(0);
    let write = |property: Property| {
        assert_eq!(property.bytes(), (0x508, &0.65f32.to_be_bytes()[..]));
        count.set(count.get() + 1);
        true
    };
    for (energy, active, expected) in [(0., 0, 1), (0.5, 0, 0), (0.2, 1, 0)] {
        let mut session = Session::default();
        let sample = read_player(0x104, energy, active, 0).unwrap();
        count.set(0);
        session.observe(&sample, 8999, &write);
        assert_eq!(count.get(), 0);
        for ms in [9000, 9001, 9999, 10000, 11501] {
            session.observe(&sample, ms, &write);
        }
        assert_eq!(count.get(), expected);
    }
}
