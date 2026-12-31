//! Process-local receivers. Synthetic packets enter the same queue as USB
//! reports. No OS devices, hooks, timers or chart data are involved.
mod packet;
#[cfg(test)]
mod tests;
#[cfg(feature = "song-benchmark")]
pub(crate) mod trial;

use crate::guitar::{Model, Player, Snapshot};
use packet::Controls;
use std::time::Instant;

pub(super) fn configuration(value: &str) -> Result<Vec<Model>, &'static str> {
    if value.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut models = Vec::new();
    for name in value.split(',') {
        if models.len() == LAYOUTS.len() {
            return Err("at most two virtual guitars are supported");
        }
        models.push(match name.trim() {
            "rock-band" => Model::RockBand,
            "guitar-hero" | "gh5" => Model::GuitarHero5,
            "world-tour" => Model::WorldTour,
            "les-paul" => Model::GuitarHero,
            "live" => Model::Live,
            "mustang" => Model::Mustang,
            "squier" => Model::Squier,
            _ => return Err("expected rock-band, guitar-hero, gh5, world-tour, les-paul, live, mustang or squier"),
        });
    }
    Ok(models)
}

// Windows virtual keys. Both layouts are disjoint even with mixed instruments.
struct Layout {
    colors: [u8; 5],
    live: [u8; 6],
    picks: [u8; 6],
    secondary: [u8; 5],
    tilt: u8,
    accessory: u8,
    half_whammy: u8,
    // Up, down, left, right, Start, Select, whammy, solo.
    commands: [u8; 8],
}

const LAYOUTS: [Layout; 2] = [
    Layout {
        colors: *b"12345",
        live: *b"123QWE",
        picks: *b"QWERTY",
        secondary: *b"QWEYU",
        tilt: b'6',
        accessory: b'7',
        half_whammy: b'8',
        commands: [38, 40, 37, 39, 32, 9, b'R', b'T'],
    },
    Layout {
        colors: *b"ZXCVB",
        live: *b"ASDZXC",
        picks: *b"ASDFGH",
        secondary: *b"ASDFG",
        tilt: b'H',
        accessory: b'9',
        half_whammy: b'0',
        commands: *b"IKJLPONM",
    },
];

#[cfg(feature = "song-benchmark")]
pub(super) fn menu_frets(live: bool) -> [u8; 2] {
    let layout = &LAYOUTS[0];
    if live {
        let [green, red, ..] = instrument_layout::Mode::GuitarLive.five_fret().buttons();
        [layout.live[green], layout.live[red]]
    } else {
        [layout.colors[0], layout.colors[1]]
    }
}

pub(super) struct Receiver {
    pub model: Model,
    layout: &'static Layout,
    controls: Controls,
    player: Player,
    #[cfg(feature = "song-benchmark")]
    trial: trial::Trial,
    #[cfg(feature = "song-benchmark")]
    primary: bool,
}

impl Receiver {
    pub fn new(index: usize, model: Model) -> Option<Self> {
        let mut receiver = Self {
            model,
            layout: LAYOUTS.get(index)?,
            controls: Controls::default(),
            player: Player::default(),
            #[cfg(feature = "song-benchmark")]
            trial: trial::Trial::default(),
            #[cfg(feature = "song-benchmark")]
            primary: index == 0,
        };
        receiver.clear();
        Some(receiver)
    }

    pub fn clear(&mut self) {
        #[cfg(feature = "song-benchmark")]
        {
            self.trial = trial::Trial::default();
        }
        self.controls = Controls::default();
        self.player = Player::default();
        // Prime latched Pro string velocities before the first actual pick.
        self.submit(Instant::now());
    }

    fn submit(&mut self, now: Instant) {
        let report = self.controls.report(self.model);
        let accepted = self.player.push(self.model, &report, now);
        debug_assert!(accepted, "Invalid simulated report for {:?}", self.model);
    }

    pub fn key(&mut self, key: u16, down: bool, now: Instant) -> bool {
        let Ok(key) = u8::try_from(key) else {
            return false;
        };
        let layout = self.layout;
        let frets: &[u8] = if self.model == Model::Live {
            &layout.live
        } else {
            &layout.colors
        };
        let pro = matches!(self.model, Model::Mustang | Model::Squier);
        if let Some(index) = frets.iter().position(|&k| k == key) {
            self.controls.frets[index] = down;
        } else if pro && let Some(index) = layout.picks.iter().position(|&k| k == key) {
            self.controls.pick(index, down);
        } else if let Some(index) = layout.commands.iter().position(|&k| k == key) {
            match index {
                0..=3 => self.controls.directions[index] = down,
                4 => self.controls.start = down,
                5 => self.controls.select = down,
                6 if !pro => self.controls.whammy = down,
                7 if self.model == Model::RockBand => self.controls.solo = down,
                _ => return false,
            }
        } else if !self.licensed_key(key, down) {
            return false;
        }
        self.submit(now);
        true
    }

    fn licensed_key(&mut self, key: u8, down: bool) -> bool {
        let layout = self.layout;
        match self.model {
            Model::Live | Model::Mustang | Model::Squier => return false,
            _ if key == layout.tilt => self.controls.tilt = down,
            _ if key == layout.half_whammy => self.controls.half_whammy = down,
            _ if key == layout.accessory => self.controls.accessory(self.model, down),
            Model::GuitarHero => return false,
            Model::RockBand | Model::WorldTour | Model::GuitarHero5 => {
                let Some(i) = layout.secondary.iter().position(|&k| k == key) else {
                    return false;
                };
                self.controls.secondary[i] = down;
            }
        }
        true
    }

    pub fn latest(&self) -> Snapshot {
        self.player.latest()
    }

    pub fn poll(&mut self, now: Instant) -> Snapshot {
        #[cfg(feature = "song-benchmark")]
        if self.primary {
            self.drive(now);
        }
        let snapshot = self.player.poll(now);
        #[cfg(feature = "song-benchmark")]
        self.trial.observe(snapshot.buttons);
        snapshot
    }
}
