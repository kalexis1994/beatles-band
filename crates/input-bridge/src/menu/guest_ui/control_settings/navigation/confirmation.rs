//! The preview takes over the native Options popup. The renderer can expire
//! the trial even while this menu is not receiving any input.
use super::{Button, Input, Item, Navigation};
use crate::{
    display::{Control, Decision},
    ui_locale::Labels,
};
use std::time::Instant;

impl Navigation {
    pub fn sync_confirmation(&mut self, input: &mut Input, now: Instant) {
        if !self.watching_output {
            return;
        }
        if !input.display.preview_active() {
            self.watching_output = false;
            self.review_seconds = None;
            self.output = input.display.current;
            self.focus(input, Some(Item::Output(Control::Apply)));
        } else if let Some(seconds) = input.display.remaining(now) {
            if self.review_seconds.is_none() {
                self.focus(input, Some(Item::Decision(Decision::Keep)));
            }
            self.review_seconds = Some(seconds);
        }
    }

    pub(super) fn confirmation_rows(&self, labels: &Labels) -> Vec<(Item, String)> {
        vec![
            (
                Item::Decision(Decision::Keep),
                labels.pc_keep_output.to_string(),
            ),
            (
                Item::Decision(Decision::Revert),
                labels.pc_revert_output.to_string(),
            ),
        ]
    }

    pub(super) fn navigate_confirmation(&mut self, input: &mut Input, edge: u16) {
        if self.review_seconds.is_none() {
            return;
        }
        if edge & (Button::Up as u16 | Button::Left as u16) != 0 {
            self.focus(input, Some(Item::Decision(Decision::Keep)));
        } else if edge & (Button::Down as u16 | Button::Right as u16) != 0 {
            self.focus(input, Some(Item::Decision(Decision::Revert)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::tap;
    use super::*;

    #[test]
    fn confirmation_traps_focus_and_returns_to_the_applied_mode() {
        let mut input = Input::default();
        input.display.available = true;
        let keep = Item::Decision(Decision::Keep);
        let revert = Item::Decision(Decision::Revert);
        let mut nav = Navigation {
            selected: Some(keep),
            review_seconds: Some(15),
            watching_output: true,
            ..Default::default()
        };
        nav.output.fullscreen = !input.display.current.fullscreen;
        assert!(nav.rows(&input).iter().map(|row| row.0).eq([keep, revert]));
        nav.focus(&mut input, Some(Item::Display));
        tap(&mut nav, &mut input, Button::RightBumper);
        assert_eq!(nav.selected, Some(keep));
        tap(&mut nav, &mut input, Button::Down);
        assert_eq!(nav.selected, Some(revert));
        tap(&mut nav, &mut input, Button::Left);
        assert_eq!(nav.selected, Some(keep));
        tap(&mut nav, &mut input, Button::Circle);
        nav.sync_confirmation(&mut input, Instant::now());
        assert_eq!(nav.selected, Some(Item::Output(Control::Apply)));
        assert_eq!(nav.output, input.display.current);
        assert!(!nav.watching_output && nav.review_seconds.is_none());
    }
}
