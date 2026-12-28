//! The draft belongs to the page. Only Save changes the running mixer.
use super::{Button, Cue, Input, Item, Navigation};
use crate::audio::{Outputs, Settings};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in super::super) enum AudioControl {
    Output,
    Microphone,
    Test,
    Volume,
    Monitor,
    Apply,
}

#[derive(Default)]
pub(in super::super) struct Editor {
    pub draft: Settings,
    pub outputs: Outputs,
    pub reading: Option<crate::audio::Reading>,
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

    pub fn endpoint(&self, input: &Input) -> Option<microphone_input::EndpointId> {
        let devices = input.lobby.microphones.available();
        match self.draft.microphone {
            Some(id) => devices.iter().find(|e| e.id.0 == id),
            None => devices.first(),
        }
        .map(|e| e.id)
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
        let mut rows = vec![
            (AudioControl::Output, &l.pc_audio_output),
            (AudioControl::Microphone, &l.pc_preferred_mic),
        ];
        if self.endpoint(input).is_some() {
            let test = if input.microphones.testing().is_some() {
                &l.pc_stop_test
            } else {
                &l.pc_mic_test
            };
            rows.extend([
                (AudioControl::Test, test),
                (AudioControl::Volume, &l.pc_mic_gain),
            ]);
        }
        rows.extend([
            (AudioControl::Monitor, &l.pc_monitor),
            (AudioControl::Apply, apply),
        ]);
        rows.into_iter()
            .map(|(control, caption)| (Item::Device(control), caption.to_string()))
            .collect()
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
            AudioControl::Volume => {
                if let Some(id) = self.endpoint(input) {
                    self.draft.adjust_volume(id, forward);
                }
            }
            AudioControl::Test => {}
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
            AudioControl::Test => {
                if let Some(id) = self.endpoint(input) {
                    input.microphones.toggle_test(id);
                }
            }
            AudioControl::Apply => match self.draft.save(input) {
                Ok(()) => {
                    input.microphones.stop_test();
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
    fn volume_edits_follow_the_endpoint_and_cancel_is_local() {
        use microphone_input::{Endpoint, EndpointId};
        let mut input = Input::default();
        let mut nav = Navigation {
            selected: Some(Item::Device(AudioControl::Microphone)),
            ..Default::default()
        };
        assert!(nav.audio.endpoint(&input).is_none());
        let devices = |ids: [u64; 2]| {
            ids.map(|id| Endpoint {
                id: EndpointId(id),
                name: "Identical".into(),
                channels: 1,
            })
        };
        input.lobby.microphones.update(devices([4, 2]).into_iter());
        assert_eq!(nav.audio.endpoint(&input), Some(EndpointId(2)));
        for button in [
            Button::Right,
            Button::Right,
            Button::Down,
            Button::Down,
            Button::Right,
            Button::Cross,
            Button::Left,
            Button::Circle,
        ] {
            tap(&mut nav, &mut input, button);
        }
        assert_eq!(nav.audio.draft.volume(EndpointId(4)), 105);
        assert_eq!(nav.audio.draft.volume(EndpointId(2)), 100);
        assert_eq!(input.audio.volume(EndpointId(4)), 100);
        input.lobby.microphones.update(devices([1, 2]).into_iter());
        assert_eq!(nav.audio.endpoint(&input), None);
        assert!(
            !nav.rows(&input)
                .iter()
                .any(|(i, _)| matches!(i, Item::Device(AudioControl::Test | AudioControl::Volume)))
        );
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
