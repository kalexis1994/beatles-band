//! Focus is independent of the selected device tab and the visible window.
use crate::{
    Input,
    controller_profiles::Family,
    keyboard_settings::{Column, InstrumentKeys},
};
use input_prompts::controls::Button;

#[repr(usize)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum Tab {
    #[default]
    Desktop,
    Gamepad,
    Midi,
}

const TABS: [Tab; 3] = [Tab::Desktop, Tab::Gamepad, Tab::Midi];
use crate::binding_grid::VISIBLE;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Item {
    Controls,
    Tab(Tab),
    Icons(usize),
    MoreMidi,
    Restore,
    Key(InstrumentKeys, usize),
}

#[derive(Default)]
pub(super) struct Navigation {
    pub selected: Option<Item>,
    pub tab: Tab,
    pub column: Column,
    pub first: usize,
    pub midi: crate::midi_inputs::Inventory,
    previous: [u16; 4],
    consumed: [u16; 4],
}

impl Navigation {
    pub fn in_settings(&self) -> bool {
        !matches!(self.selected, None | Some(Item::Controls))
    }

    pub fn rows(&self, input: &Input) -> Vec<(Item, String)> {
        let labels = &input.labels;
        if !self.in_settings() {
            return vec![(Item::Controls, labels.pc_controls.to_string())];
        }
        let mut rows = vec![
            (
                Item::Tab(Tab::Desktop),
                labels.pc_keyboard_mouse.to_string(),
            ),
            (Item::Tab(Tab::Gamepad), labels.pc_gamepad_tab.to_string()),
            (Item::Tab(Tab::Midi), "MIDI".into()),
        ];
        if self.tab == Tab::Desktop {
            for group in [InstrumentKeys::Strings, InstrumentKeys::Drums] {
                rows.extend(
                    group
                        .captions(labels)
                        .into_iter()
                        .enumerate()
                        .map(|(i, caption)| (Item::Key(group, i), caption.to_owned())),
                );
            }
        } else if self.tab == Tab::Midi {
            if self.midi.names.len() > VISIBLE {
                rows.push((Item::MoreMidi, labels.pc_more.to_string()));
            }
            return rows;
        } else {
            for port in 1..crate::local_lobby::PORT_COUNT {
                let profiles = &input.lobby.profiles;
                if !input.lobby.connected(port) {
                    continue;
                }
                let name = |family: Family| match family {
                    Family::Xbox => "XBOX",
                    Family::DualSense => "PLAYSTATION",
                };
                let detected = name(profiles.detected(port));
                let mode = profiles
                    .preference(port)
                    .map(name)
                    .unwrap_or(&labels.pc_auto);
                rows.push((
                    Item::Icons(port),
                    format!("{} {port} ({detected})     -     {mode}", labels.pc_gamepad),
                ));
            }
        }
        rows.push((Item::Restore, labels.pc_restore.to_string()));
        rows
    }

    pub fn focus(&mut self, input: &mut Input, item: Option<Item>) {
        if self.selected != item {
            input.keyboard.listening = None;
        }
        self.selected = item;
    }

    fn open(&mut self, tab: Tab) {
        self.tab = tab;
        self.first = 0;
        self.column = Column::Primary;
        self.selected = Some(Item::Tab(tab));
    }

    pub fn activate(&mut self, input: &mut Input) {
        match self.selected {
            Some(Item::Controls) => self.open(Tab::Desktop),
            Some(Item::Tab(tab)) => self.open(tab),
            Some(Item::MoreMidi) => {
                self.first += VISIBLE;
                if self.first >= self.midi.names.len() {
                    self.first = 0;
                }
            }
            Some(Item::Icons(port)) => {
                input.lobby.profiles.cycle_prompts(port);
                input.controls_changed = true;
            }
            Some(Item::Key(group, i)) => input.keyboard.listening = Some((group, i, self.column)),
            Some(Item::Restore) => {
                input.keyboard = Default::default();
                input.lobby.profiles.restore_preferences();
                input.controls_changed = true;
            }
            None => {}
        }
    }

    pub fn back(&mut self, input: &mut Input) -> bool {
        if input.keyboard.listening.take().is_some() {
            return true;
        }
        if !self.in_settings() {
            return false;
        }
        self.selected = Some(Item::Controls);
        true
    }

    pub fn scroll(&mut self, input: &mut Input, items: &[Item]) {
        if !self.in_settings() || self.tab != Tab::Desktop {
            input.binding_scroll = 0;
            return;
        }
        let actions = &items[TABS.len()..items.len() - 1];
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

    fn navigate(&mut self, input: &mut Input, edge: u16, items: &[Item]) {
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
            return;
        }
        if matches!(self.selected, Some(Item::Key(..))) {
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
        let next = if pressed(Button::Up) {
            if index <= TABS.len() {
                Item::Tab(self.tab)
            } else {
                items[index - 1]
            }
        } else if pressed(Button::Down) {
            if index < TABS.len() {
                let first = if self.tab == Tab::Desktop {
                    self.first
                } else {
                    0
                };
                let Some(&row) = items.get(TABS.len() + first) else {
                    return;
                };
                row
            } else {
                items[(index + 1).min(items.len() - 1)]
            }
        } else {
            return;
        };
        self.focus(input, Some(next));
    }

    /// Return false to leave normal native navigation untouched.
    pub fn route(
        &mut self,
        input: &mut Input,
        port: usize,
        buttons: u16,
        last_native: bool,
        items: &[Item],
    ) -> bool {
        let Some(previous) = self.previous.get_mut(port) else {
            return false;
        };
        let edge = buttons & !*previous;
        *previous = buttons;
        self.consumed[port] &= buttons;
        let down = Button::Down as u16;
        let up = Button::Up as u16;
        if self.selected.is_none() {
            if last_native && edge & down != 0 {
                self.selected = Some(Item::Controls);
                return true;
            }
            return self.consumed[port] != 0;
        }
        if edge & Button::Circle as u16 != 0 {
            return self.back(input);
        }
        if input.keyboard.listening.is_some() {
            return true;
        }
        if edge & Button::Cross as u16 != 0 {
            self.activate(input);
        } else if self.selected == Some(Item::Controls) {
            if edge & up != 0 {
                self.consumed[port] |= up;
                self.focus(input, None);
            }
        } else if edge != 0
            && items.len() >= TABS.len()
            && items
                .first()
                .is_some_and(|item| matches!(item, Item::Tab(_)))
        {
            self.navigate(input, edge, items);
        }
        true
    }
}

#[cfg(test)]
mod tests;
