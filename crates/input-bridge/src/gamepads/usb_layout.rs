//! Synthetic hardware wiring only. These values are never used as a saved
//! mapping. Each model must be learned independently by the Controls menu.
use std::ffi::CStr;

#[derive(Clone, Copy, Debug)]
pub(super) enum Strum {
    Hat,
    Buttons { up: u8, down: u8 },
    Axis { index: u8, up: i16, down: i16 },
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Whammy {
    pub axis: u8,
    rest: i16,
    full: i16,
}

impl Whammy {
    pub fn position(self, travel: u8) -> i16 {
        let rest = i32::from(self.rest);
        let span = i32::from(self.full) - rest;
        (rest + span * i32::from(travel) / 255) as i16
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Layout {
    pub command: &'static str,
    pub name: &'static CStr,
    pub product: u16,
    pub frets: [u8; 5],
    pub start: u8,
    pub select: u8,
    pub strum: Strum,
    pub whammy: Whammy,
}

pub(super) enum Signal {
    Button(u8, bool),
    Hat(i8),
    Axis(u8, i16),
}

impl Layout {
    pub fn signal(self, action: &str, travel: u8) -> Option<Signal> {
        let pressed = travel != 0;
        let index = match action {
            "green" => self.frets[0],
            "red" => self.frets[1],
            "yellow" => self.frets[2],
            "blue" => self.frets[3],
            "orange" => self.frets[4],
            "start" => self.start,
            "select" => self.select,
            "whammy" => return Some(Signal::Axis(self.whammy.axis, self.whammy.position(travel))),
            "up" | "down" => {
                let upward = action == "up";
                match self.strum {
                    Strum::Hat => {
                        return Some(Signal::Hat(if !pressed {
                            0
                        } else if upward {
                            1
                        } else {
                            -1
                        }));
                    }
                    Strum::Buttons { up, down } => {
                        if upward {
                            up
                        } else {
                            down
                        }
                    }
                    Strum::Axis { index, up, down } => {
                        let peak = if upward { up } else { down };
                        let value = i32::from(peak) * i32::from(travel) / 255;
                        return Some(Signal::Axis(index, value as i16));
                    }
                }
            }
            _ => return None,
        };
        Some(Signal::Button(index, pressed))
    }

    pub fn button_count(self) -> u16 {
        let highest = self
            .frets
            .into_iter()
            .fold(self.start.max(self.select), u8::max);
        let highest = match self.strum {
            Strum::Buttons { up, down } => highest.max(up).max(down),
            _ => highest,
        };
        u16::from(highest) + 1
    }

    pub fn axis_count(self) -> u16 {
        let highest = match self.strum {
            Strum::Axis { index, .. } => self.whammy.axis.max(index),
            _ => self.whammy.axis,
        };
        u16::from(highest) + 1
    }
}

pub(super) const LAYOUTS: [Layout; 4] = [
    Layout {
        command: "connect",
        name: c"Five-Fret USB Guitar",
        product: 0x5522,
        frets: [4, 0, 2, 1, 3],
        start: 5,
        select: 6,
        strum: Strum::Hat,
        whammy: Whammy {
            axis: 0,
            rest: 0,
            full: i16::MAX,
        },
    },
    Layout {
        command: "connect-buttons",
        name: c"USB Switch Guitar",
        product: 0x5523,
        frets: [0, 1, 2, 3, 4],
        start: 9,
        select: 8,
        strum: Strum::Buttons { up: 7, down: 5 },
        whammy: Whammy {
            axis: 1,
            rest: i16::MAX,
            full: i16::MIN,
        },
    },
    Layout {
        command: "connect-axis",
        name: c"USB Analog Guitar",
        product: 0x5524,
        frets: [6, 4, 2, 0, 7],
        start: 1,
        select: 3,
        strum: Strum::Axis {
            index: 0,
            up: i16::MIN,
            down: i16::MAX,
        },
        whammy: Whammy {
            axis: 2,
            rest: i16::MIN,
            full: i16::MAX,
        },
    },
    Layout {
        command: "connect-reverse",
        name: c"USB Reverse Guitar",
        product: 0x5525,
        frets: [9, 3, 11, 5, 2],
        start: 7,
        select: 1,
        strum: Strum::Axis {
            index: 3,
            up: 24000,
            down: -18000,
        },
        whammy: Whammy {
            axis: 0,
            rest: 12000,
            full: -12000,
        },
    },
];
