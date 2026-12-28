//! The draft belongs to the page. Only Save changes the running mixer.
use super::{Button, Cue, Input, Item, Navigation};
use crate::audio::{Outputs, Settings};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in super::super) enum AudioControl {
    Output,
    Microphone,
    Monitor,
    Apply,
}

#[derive(Default)]
pub(in super::super) struct Editor {
    pub draft: Settings,
    pub outputs: Outputs,
    pub editing: Option<Settings>,
    saved: bool,
    failed: bool,
}

fn cycle<T: PartialEq>(current: &mut Option<T>, available: impl Iterator<Item = T>, forward: bool) {
    let mut choices = std::iter::once(None)
        .chain(available.map(Some))
        .collect::<Vec<_>>();
    let count = choices.len();
    let index = choices.iter().position(|v| v == current).map_or(0, |i| {
        if forward {
            (i + 1) % count
        } else {
            (i + count - 1) % count
        }
    });
    *current = choices.swap_remove(index);
}

impl Editor {
    pub(super) fn open(input: &Input) -> Self {
        Self {
            draft: input.audio.clone(),
            ..Self::default()
        }
    }

    pub(super) fn rows(&self, input: &Input) -> Vec<(Item, String)> {
        let l = &input.labels;
        let apply = if self.failed {
            &l.pc_display_error
        } else if self.saved && self.draft == input.audio {
            &l.pc_display_saved
        } else {
            &l.pc_apply_profile
        };
        [
            (AudioControl::Output, &l.pc_audio_output),
            (AudioControl::Microphone, &l.pc_preferred_mic),
            (AudioControl::Monitor, &l.pc_monitor),
            (AudioControl::Apply, apply),
        ]
        .map(|(control, caption)| (Item::Device(control), caption.to_string()))
        .into()
    }

    pub(super) fn cancel_edit(&mut self) -> bool {
        let Some(previous) = self.editing.take() else {
            return false;
        };
        self.draft = previous;
        true
    }

    fn change(&mut self, input: &Input, control: AudioControl, forward: bool) {
        self.failed = false;
        match control {
            AudioControl::Output => cycle(
                &mut self.draft.output,
                self.outputs.devices.iter().map(|(id, _)| id.clone()),
                forward,
            ),
            AudioControl::Microphone => cycle(
                &mut self.draft.microphone,
                input.lobby.microphones.available().iter().map(|e| e.id.0),
                forward,
            ),
            AudioControl::Monitor => self.draft.monitor = !self.draft.monitor,
            AudioControl::Apply => {}
        }
    }

    pub(super) fn activate(
        &mut self,
        input: &mut Input,
        control: AudioControl,
        arrow: Option<u32>,
    ) {
        use super::super::display_page;
        match control {
            AudioControl::Apply => match self.draft.save(input) {
                Ok(()) => {
                    self.saved = true;
                    self.failed = false;
                }
                Err(e) => {
                    eprintln!("[audio] Cannot save settings: {e}");
                    self.failed = true;
                }
            },
            AudioControl::Monitor => self.change(input, control, true),
            _ => {
                if let Some(id) = arrow.filter(|&id| display_page::is_arrow(id)) {
                    self.change(input, control, display_page::is_forward(id));
                } else if self.editing.take().is_none() {
                    self.editing = Some(self.draft.clone());
                }
            }
        }
    }
}

impl Navigation {
    pub fn in_audio(&self) -> bool {
        matches!(self.selected, Some(Item::Device(_)))
    }

    pub(super) fn navigate_audio(&mut self, input: &mut Input, edge: u16, items: &[Item]) {
        let Some(Item::Device(control)) = self.selected else {
            return;
        };
        let pressed = |button: Button| edge & button as u16 != 0;
        if pressed(Button::Left) || pressed(Button::Right) {
            let before = self.audio.draft.clone();
            self.audio.change(input, control, pressed(Button::Right));
            if before != self.audio.draft {
                self.pending_cue = Some(Cue::Focus);
            }
        } else if self.audio.editing.is_none() && (pressed(Button::Up) || pressed(Button::Down)) {
            let Some(index) = items.iter().position(|item| Some(*item) == self.selected) else {
                return;
            };
            let next = if pressed(Button::Down) {
                index + 1
            } else {
                index.saturating_sub(1)
            };
            if let Some(item @ Item::Device(_)) = items.get(next) {
                self.focus(input, Some(*item));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::tap;
    use super::*;
    #[test]
    fn stale_device_returns_to_automatic_before_selecting_a_replacement() {
        let mut id = Some(17);
        for (forward, expected) in [
            (true, None),
            (false, Some(4)),
            (false, Some(2)),
            (true, Some(4)),
            (true, None),
        ] {
            cycle(&mut id, [2, 4].into_iter(), forward);
            assert_eq!(id, expected);
        }
    }

    #[test]
    fn cancel_reverts_device_edit_and_leaving_does_not_apply_the_draft() {
        let mut input = Input::default();
        input.display.available = true;
        let mut nav = Navigation::default();
        for key in [Button::Down, Button::Down, Button::Down, Button::Cross] {
            tap(&mut nav, &mut input, key);
        }
        assert!(nav.in_audio());
        nav.audio
            .outputs
            .devices
            .push(("abc".into(), "Headphones".into()));
        tap(&mut nav, &mut input, Button::Cross);
        tap(&mut nav, &mut input, Button::Right);
        assert_eq!(nav.audio.draft.output.as_deref(), Some("abc"));
        tap(&mut nav, &mut input, Button::Circle);
        assert_eq!(nav.audio.draft.output, None);
        for key in [Button::Down, Button::Down, Button::Cross] {
            tap(&mut nav, &mut input, key);
        }
        assert!(nav.audio.draft.monitor);
        tap(&mut nav, &mut input, Button::Circle);
        assert_eq!(nav.selected, Some(Item::Audio));
        assert!(!input.audio.monitor);
    }
}
