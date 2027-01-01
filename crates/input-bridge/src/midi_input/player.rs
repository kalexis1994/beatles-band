//! One endpoint owns its notes, wheel positions and unread edges across pad polls.
use super::{Bank, Context, Message, Profile, Trigger, mapped_button, playing_bank};
use crate::drum_surface::strikes::{Strike, Strikes};
use crate::midi_motion::{Axis, Motion, Travel};
use input_prompts::controls::Button;
use std::collections::{BTreeMap, VecDeque};
use std::time::Instant;

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Report {
    pub buttons: u16,
    pub whammy: Option<u8>,
}

#[derive(Default)]
pub(super) struct Player {
    context: Context,
    bass: bool,
    held: BTreeMap<(u8, Trigger), u16>,
    pending: [u16; 16],
    motions: BTreeMap<(u8, Axis), Motion>,
    whammy: BTreeMap<(u8, Trigger), u8>,
    strokes: VecDeque<(u8, u16)>,
    last_stroke: u16,
    strikes: Strikes<u8>,
}

impl Player {
    pub fn set_context(&mut self, context: Context, bass: bool) {
        if (self.context, self.bass) != (context, bass) {
            *self = Self {
                context,
                bass,
                ..Default::default()
            };
        }
    }

    pub fn apply(&mut self, profile: &Profile, channel: u8, event: Message, at: Instant) {
        let index = usize::from(channel);
        if index >= self.pending.len() {
            return;
        };
        match event {
            Message::Silence => {
                self.held.retain(|(ch, _), _| *ch != channel);
                self.pending[index] = 0;
                self.strokes.retain(|(ch, _)| *ch != channel);
                self.strikes.silence(channel);
                self.motions.retain(|(ch, _), _| *ch != channel);
                self.whammy.retain(|(ch, _), _| *ch != channel);
            }
            Message::Release(key) => self.digital(profile, channel, key, false),
            Message::Press(key, velocity) => {
                if matches!(key, Trigger::Note(_))
                    && playing_bank(profile, channel, self.context, self.bass) == Some(Bank::Drums)
                    && let Some(surface) = profile.bindings.surface(key)
                {
                    self.strikes.push(Strike {
                        surface,
                        source: channel,
                        velocity,
                        at,
                    });
                } else {
                    self.digital(profile, channel, key, true);
                }
            }
            Message::Axis(axis, value) => self.apply_axis(profile, channel, axis, value),
        }
    }

    fn digital(&mut self, profile: &Profile, channel: u8, key: Trigger, pressed: bool) {
        if !pressed {
            self.held.remove(&(channel, key));
            self.whammy.remove(&(channel, key));
        } else if playing_bank(profile, channel, self.context, self.bass) == Some(Bank::Strings)
            && profile.bindings.whammy(key)
        {
            self.whammy.insert((channel, key), 255);
        } else if let Some(button) = mapped_button(profile, channel, key, self.context, self.bass)
            && self.held.insert((channel, key), button as u16).is_none()
        {
            self.pending[channel as usize] |= button as u16;
        }
    }

    fn apply_axis(&mut self, profile: &Profile, channel: u8, axis: Axis, value: u16) {
        let bank = playing_bank(profile, channel, self.context, self.bass);
        let full = Trigger::Motion(axis, Travel::Full);
        if bank == Some(Bank::Strings) && profile.bindings.whammy(full) {
            self.whammy.insert((channel, full), axis.whammy(value));
            return;
        }
        // Digital CC pedals keep their press/release semantics. The selected
        // instrument takes precedence over a menu binding on the same CC.
        let routed = bank.filter(|&bank| profile.bindings.uses_axis(bank, axis));
        let source = if matches!(self.context, Context::Menu | Context::SelectingRole) {
            profile.menu_axis_bank(channel, axis)
        } else {
            routed.unwrap_or(Bank::General)
        };
        if let Axis::Cc(number) = axis
            && !profile.bindings.uses_motion(source, axis)
        {
            self.digital(profile, channel, Trigger::Control(number), value >= 64);
            return;
        }
        let motion = self.motions.entry((channel, axis)).or_default();
        let previous = motion.active;
        motion.update(axis, value);
        let active = motion.active;
        if let Some(last) = previous
            && active != previous
        {
            self.held.remove(&(channel, Trigger::Motion(axis, last)));
        }
        let Some(travel) = active.filter(|_| active != previous) else {
            return;
        };
        let key = Trigger::Motion(axis, travel);
        let button = match routed {
            Some(instrument) => profile.bindings.button(instrument, key),
            None => mapped_button(profile, channel, key, self.context, self.bass),
        };
        let Some(button) = button else { return };
        if bank == Some(Bank::Strings) && matches!(button, Button::Up | Button::Down) {
            if self.strokes.len() < 8 {
                self.strokes.push_back((channel, button as u16));
            }
        } else {
            if axis == Axis::Pitch {
                self.held.insert((channel, key), button as u16);
            }
            self.pending[channel as usize] |= button as u16;
        }
    }

    #[cfg(test)]
    pub fn report(&mut self) -> Report {
        self.report_for(Default::default())
    }

    pub fn report_for(&mut self, targets: crate::drum_surface::Targets) -> Report {
        // Successive strokes in the same direction need a release between reports.
        self.last_stroke = match self.strokes.front() {
            Some(&(_, next)) if next != self.last_stroke => {
                self.strokes.pop_front();
                next
            }
            _ => 0,
        };
        let taps = std::mem::take(&mut self.pending)
            .into_iter()
            .fold(self.last_stroke, |bits, channel| bits | channel);
        let mut buttons = self.held.values().fold(taps, |bits, held| bits | held);
        if self.context == Context::PlayingDrums {
            buttons = self.strikes.poll(buttons, targets, |strike| {
                #[cfg(not(feature = "song-benchmark"))]
                let _ = strike;
                #[cfg(feature = "song-benchmark")]
                crate::benchmark::report(format!(
                    "drum-strike surface={:?} channel={} velocity={} age_us={}",
                    strike.surface,
                    strike.source + 1,
                    strike.velocity,
                    strike.at.elapsed().as_micros()
                ));
            });
        }
        Report {
            buttons,
            whammy: if self.context == Context::PlayingGuitar {
                Some(self.whammy.values().copied().max().unwrap_or(0))
            } else {
                None
            },
        }
    }
}
