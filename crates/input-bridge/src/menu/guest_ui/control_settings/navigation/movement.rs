//! Vertical movement follows the active tab in each horizontal group.
use super::{Button, Column, Cue, Input, Item, MidiControl, Navigation, TABS, Tab, VISIBLE};

impl Navigation {
    pub fn scroll(&mut self, input: &mut Input, items: &[Item]) {
        if !self.in_settings() || !self.has_bindings() {
            input.binding_scroll = 0;
            return;
        }
        let Some(start) = items.iter().position(|item| matches!(item, Item::Key(..))) else {
            return;
        };
        let actions = &items[start..];
        let count = actions
            .iter()
            .take_while(|item| matches!(item, Item::Key(..)))
            .count();
        let actions = &actions[..count];
        let steps = input.binding_scroll / 120;
        input.binding_scroll %= 120;
        if steps != 0 {
            self.first = self
                .first
                .saturating_add_signed(-isize::from(steps))
                .min(actions.len().saturating_sub(VISIBLE));
        }
        if let Some(i) = actions.iter().position(|item| Some(*item) == self.selected) {
            if steps == 0 {
                self.first = self.first.clamp((i + 1).saturating_sub(VISIBLE), i);
            } else {
                self.selected = Some(actions[i.clamp(self.first, self.first + VISIBLE - 1)]);
            }
        }
    }

    pub(super) fn navigate(&mut self, input: &mut Input, edge: u16, items: &[Item]) {
        let pressed = |button: Button| edge & button as u16 != 0;
        let direction = if pressed(Button::LeftBumper)
            || (matches!(self.selected, Some(Item::Tab(_))) && pressed(Button::Left))
        {
            -1
        } else if pressed(Button::RightBumper)
            || (matches!(self.selected, Some(Item::Tab(_))) && pressed(Button::Right))
        {
            1
        } else {
            0
        };
        if direction != 0 {
            let index = TABS
                .iter()
                .position(|tab| *tab == self.tab)
                .unwrap_or_default();
            self.open(TABS[index.saturating_add_signed(direction).min(TABS.len() - 1)]);
            self.validate_device(input);
            return;
        }
        if let Some(Item::Midi(control @ (MidiControl::Mode | MidiControl::Instrument(_)))) =
            self.selected
            && (pressed(Button::Left) || pressed(Button::Right))
        {
            self.change_midi(input, control, pressed(Button::Right));
            self.pending_cue = Some(Cue::Focus);
            return;
        }
        if self.tab == Tab::Desktop && matches!(self.selected, Some(Item::Key(..))) {
            if pressed(Button::Left) {
                self.column = Column::Primary;
            }
            if pressed(Button::Right) {
                self.column = Column::Alternate;
            }
        }
        let Some(index) = items.iter().position(|item| Some(*item) == self.selected) else {
            return;
        };
        if let Some(Item::Gamepad(_)) = self.selected
            && (pressed(Button::Left) || pressed(Button::Right))
        {
            let next = if pressed(Button::Left) {
                index.saturating_sub(1)
            } else {
                index + 1
            };
            if let Some(&Item::Gamepad(port)) = items.get(next) {
                self.switch_gamepad(input, port);
            }
            return;
        }
        let next = if pressed(Button::Up) {
            self.previous_row(items, index)
        } else if pressed(Button::Down) {
            self.next_row(items, index)
        } else {
            None
        };
        if let Some(row) = next {
            self.focus(input, Some(row));
        }
    }

    fn active_subtab(&self, items: &[Item]) -> Option<Item> {
        self.editing_port()
            .map(Item::Gamepad)
            .filter(|tab| items.contains(tab))
    }

    fn previous_row(&self, items: &[Item], index: usize) -> Option<Item> {
        if matches!(items[index], Item::Tab(_) | Item::Gamepad(_)) {
            return Some(Item::Tab(self.tab));
        }
        match *items.get(index.checked_sub(1)?)? {
            Item::Tab(_) => Some(Item::Tab(self.tab)),
            Item::Gamepad(_) => self.active_subtab(items),
            previous => Some(previous),
        }
    }

    fn next_row(&self, items: &[Item], index: usize) -> Option<Item> {
        match items[index] {
            Item::Tab(_) | Item::Gamepad(_) => {
                if matches!(items[index], Item::Tab(_))
                    && let Some(tab) = self.active_subtab(items)
                {
                    return Some(tab);
                }
                // Binding lists remember their scroll offset. MIDI rows already
                // contain only the visible page, so enter at its first item.
                if self.has_bindings() {
                    items
                        .iter()
                        .filter(|item| matches!(item, Item::Key(..)))
                        .nth(self.first)
                        .copied()
                } else {
                    items.get(TABS.len()).copied()
                }
            }
            _ => items.get(index + 1).copied(),
        }
    }
}
