//! Opt-in accessory exercise on the first emulated guitar. Keep the
//! existing elapsed-time fret sweep independent of charts and scoring.
use super::{Model, Receiver};
use std::{sync::LazyLock, time::Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Test {
    Tilt,
    Pedal,
    Control,
    MixBypass,
    MixSweep,
}

impl Test {
    pub(crate) fn measures_mix(self) -> bool {
        matches!(self, Self::MixBypass | Self::MixSweep)
    }
}

pub(crate) fn selected() -> Option<Test> {
    static TEST: LazyLock<Option<Test>> = LazyLock::new(|| {
        let root = std::path::PathBuf::from(std::env::var_os("BAND_USER_ROOT")?);
        if !root.is_absolute()
            || !root.join("guitar-effects.fixture").is_file()
            || std::env::var("BAND_BENCHMARK").as_deref() != Ok("1")
            || std::env::var("BAND_GUITAR_TRIAL").as_deref() != Ok("1")
        {
            return None;
        }
        match (
            std::env::var("BAND_VIRTUAL_GUITARS").ok()?.as_str(),
            std::env::var("BAND_GUITAR_EFFECTS").ok()?.as_str(),
        ) {
            ("rock-band" | "gh5", "tilt") => Some(Test::Tilt),
            ("rock-band", "mix-bypass") => Some(Test::MixBypass),
            ("rock-band", "mix-sweep") => Some(Test::MixSweep),
            ("gh5", "pedal") => Some(Test::Pedal),
            ("rock-band" | "gh5", "control") => Some(Test::Control),
            _ => None,
        }
    });
    *TEST
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Gesture {
    tilt: bool,
    accessory: bool,
}

impl Gesture {
    fn at(model: Model, test: Test, ms: u32) -> Self {
        let active = (11_500..12_900).contains(&ms);
        let cycle = match test {
            Test::MixBypass => false,
            Test::MixSweep => {
                (4000..9000).contains(&ms) && ms % 1000 < 300
                    || (12000..19500).contains(&ms) && ms % 1500 < 300
            }
            _ => ((4000..9000).contains(&ms) || (13000..18000).contains(&ms)) && ms % 1000 < 300,
        };
        Self {
            tilt: active && (test == Test::Tilt || test.measures_mix()),
            accessory: match model {
                Model::RockBand => cycle,
                Model::GuitarHero5 => active && test == Test::Pedal,
                _ => false,
            },
        }
    }
}

impl Receiver {
    pub(super) fn play_gesture(&mut self, test: Test, ms: u32, now: Instant) {
        let next = Gesture::at(self.model, test, ms);
        let last = self.trial.effects;
        if next == last {
            return;
        }
        self.trial.effects = next;
        for (key, previous, held) in [
            (self.layout.tilt, last.tilt, next.tilt),
            (self.layout.accessory, last.accessory, next.accessory),
        ] {
            if previous != held {
                self.key(key.into(), held, now);
                crate::benchmark::report(format!(
                    "accessory ms={ms} model={:?} test={test:?} tilt={} accessory={}",
                    self.model, next.tilt, next.accessory
                ));
            }
        }
    }
}

pub(crate) fn trace_pad(buttons: u16, pickup: Option<u8>) {
    use input_prompts::controls::Button;
    use std::cell::Cell;
    if selected().is_none() {
        return;
    }
    thread_local! {static LAST:Cell<(bool,bool,Option<u8>)>=const{Cell::new((false,false,None))};}
    let r1 = buttons & Button::RightBumper as u16 != 0;
    let select = buttons & Button::Select as u16 != 0;
    let signal = (r1, select, pickup);
    if LAST.with(|l| l.replace(signal)) != signal {
        crate::benchmark::report(format!(
            "guitar-pad ms={} r1={r1} select={select} pickup={pickup:?}",
            super::running_time_ms().unwrap_or_default()
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use input_prompts::controls::Button;
    #[test]
    fn paired_measurements_share_activation_and_hold_each_preset() {
        let mut receiver = Receiver::new(0, Model::RockBand).unwrap();
        let start = Instant::now();
        for ms in (0..20500).step_by(17) {
            let sweep = Gesture::at(Model::RockBand, Test::MixSweep, ms);
            let bypass = Gesture::at(Model::RockBand, Test::MixBypass, ms);
            assert!(!bypass.accessory);
            assert_eq!(sweep.tilt, bypass.tilt);
            let now = start + std::time::Duration::from_millis(ms.into());
            receiver.play_gesture(Test::MixSweep, ms, now);
            let frame = receiver.player.poll(now);
            let (_, pickup) = frame.route(frame.buttons, true);
            if (12000..19500).contains(&ms) && (ms % 1500) > 250 {
                let index = (ms - 12000) / 1500;
                assert_eq!(pickup, Some([25, 76, 150, 178, 229][index as usize]));
            }
        }
    }

    #[test]
    fn only_the_requested_activation_signal_reaches_gameplay() {
        for (model, test, signal) in [
            (Model::RockBand, Test::Tilt, Button::RightBumper as u16),
            (Model::GuitarHero5, Test::Tilt, Button::RightBumper as u16),
            (Model::GuitarHero5, Test::Pedal, Button::Select as u16),
            (Model::RockBand, Test::Control, 0),
            (Model::GuitarHero5, Test::Control, 0),
        ] {
            let mut receiver = Receiver::new(0, model).unwrap();
            let now = Instant::now();
            let mut seen = Vec::new();
            for ms in (0..21000).step_by(17) {
                receiver.play_gesture(test, ms, now);
                let frame = receiver.player.poll(now);
                let (buttons, pickup) = frame.route(frame.buttons, true);
                assert_eq!(
                    buttons,
                    if (11500..12900).contains(&ms) {
                        signal
                    } else {
                        0
                    }
                );
                assert_eq!(frame.route(frame.buttons, false), (0, None));
                if let Some(value) = pickup
                    && seen.last() != Some(&value)
                {
                    seen.push(value);
                }
            }
            if model == Model::RockBand {
                assert_eq!(seen, [25, 76, 150, 178, 229].repeat(2));
            } else {
                assert!(seen.is_empty());
            }
        }
    }
}
