//! BLES00532 TaskMgr and Rnd. Read the same timeline as DeltaSeconds
//! (0x005A1C00), including the elapsed time restored by WorldDir::Poll.
use super::steps::{Cadence, Sample};

const TASK_MANAGER: u32 = 0x00cf_b740;
const TASK_VTABLE: u32 = 0x00b0_9d00;
const RENDERER: u32 = 0x00c1_65d0;

fn time_array(read: &impl Fn(u32) -> u32) -> Option<u32> {
    if read(TASK_MANAGER) != TASK_VTABLE {
        return None;
    }
    let timeline = read(TASK_MANAGER + 0x28);
    ((0x1000_0000..=0x1fff_ffe8).contains(&timeline) && timeline.is_multiple_of(4))
        .then_some(timeline)
}

/// The note highway polls at full rate, even under a film look.
pub(super) fn delta_seconds(read: impl Fn(u32) -> u32) -> Option<f64> {
    let timeline = time_array(&read)?;
    let now = f32::from_bits(read(timeline + 0x10));
    let previous = f32::from_bits(read(timeline + 0x14));
    Some(f64::from(now - previous))
}

pub(super) fn sample(read: impl Fn(u32) -> u32) -> Option<Sample> {
    let timeline = time_array(&read)?;
    let seconds = f32::from_bits(read(timeline + 0x10));
    // Rnd alternates world and character passes at 30 Hz. The first
    // combined pass of a film shot still belongs to that same timeline.
    let cadence = match (read(RENDERER + 0x128), read(RENDERER + 0x130)) {
        (30, 1 | 2 | 7) => Cadence::Film,
        (0 | 60, 7) => Cadence::Full,
        _ => return None,
    };
    seconds.is_finite().then_some(Sample {
        seconds: f64::from(seconds),
        cadence,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(pointer: u32, seconds: f32, look: u32, command: u32) -> Option<Sample> {
        sample(|address| match address {
            TASK_MANAGER => TASK_VTABLE,
            0x00cf_b768 => pointer,
            0x1150_4e74 => seconds.to_bits(),
            0x00c1_66f8 => look,
            0x00c1_6700 => command,
            _ => panic!("unexpected guest read at {address:x}"),
        })
    }

    #[test]
    fn combined_pass_at_film_start_keeps_the_same_rate_as_split_passes() {
        for command in [7, 1, 2] {
            let time = scene(0x1150_4e64, 1.5, 30, command).unwrap();
            assert!(time.cadence == Cadence::Film);
            assert_eq!(time.seconds, 1.5);
        }
        assert!(scene(0x1150_4e64, 0., 0, 7).unwrap().cadence == Cadence::Full);
    }

    #[test]
    fn unrecognized_timing_falls_back_without_invalid_reads() {
        assert!(sample(|_| 0).is_none());
        assert!(delta_seconds(|_| 0).is_none());
        for pointer in [0, 0x1150_4e65, 0x1fff_ffec, 0x1fff_fff0, u32::MAX] {
            assert!(scene(pointer, 0., 30, 1).is_none());
        }
        assert!(scene(0x1150_4e64, f32::NAN, 30, 2).is_none());
        assert!(scene(0x1150_4e64, 1., 0, 1).is_none());
        assert!(scene(0x1150_4e64, 1., 30, 5).is_none());
    }
}
