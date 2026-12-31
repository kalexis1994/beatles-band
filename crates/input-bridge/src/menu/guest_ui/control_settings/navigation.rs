//! Focus is independent of the selected device tab and the visible window.
use crate::game_settings::GameOption;
use crate::{Input, instrument_bindings::InstrumentKeys, keyboard_settings::Column, menu::Cue};
use input_prompts::controls::Button;

#[repr(usize)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum Tab {
    #[default]
    Desktop,
    Gamepad,
    Midi,
    #[cfg(windows)]
    Guitar,
}

mod audio;
pub(super) use audio::AudioControl;
mod confirmation;
mod display;
pub(super) use display::OutputTab;
mod gamepads;
mod midi;
mod movement;
mod rows;
pub(super) use midi::MidiControl;
#[cfg(windows)]
mod guitars;
#[cfg(windows)]
pub(super) use guitars::{GuitarControl, Notice};
pub(super) const TABS: [Tab; crate::settings_art::TAB_COUNT] = [
    Tab::Desktop,
    Tab::Gamepad,
    Tab::Midi,
    #[cfg(windows)]
    Tab::Guitar,
];
use crate::binding_grid::VISIBLE;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Item {
    Controls,
    Display,
    Audio,
    Updates,
    Game(GameOption),
    Device(AudioControl),
    Decision(crate::display::Decision),
    OutputTab(OutputTab),
    Output(crate::display::Control),
    Tab(Tab),
    Gamepad(usize),
    Midi(MidiControl),
    #[cfg(windows)]
    Guitar(GuitarControl),
    Restore,
    Key(InstrumentKeys, usize),
}

#[derive(Default)]
pub(super) struct Navigation {
    pub selected: Option<Item>,
    pub tab: Tab,
    pub audio: audio::Editor,
    pub output_tab: OutputTab,
    pub output: crate::display::Settings,
    pub applied_panel: bool,
    pub review_seconds: Option<u8>,
    watching_output: bool,
    pub arrow: Option<u32>,
    pub editing_output: Option<crate::display::Settings>,
    pub column: Column,
    pending_cue: Option<Cue>,
    last_focus: Option<(Item, Column)>,
    pub first: usize,
    // A replacement on the same port must never inherit an open editor.
    edited_pad: Option<(usize, u32)>,
    #[cfg(windows)]
    pub guitars: guitars::Editor,
    pub midi: crate::midi_inputs::Inventory,
    edited_midi: Option<String>,
    pub midi_bindings: bool,
    previous: [u16; 4],
    consumed: [u16; 4],
}

impl Navigation {
    /// Emit at most one sound for the settled selection. Returning to an
    /// unchanged native row is silent in PanelDir, so handle that case here.
    pub fn take_cue(&mut self, native_focus_unchanged: bool) -> Option<Cue> {
        let focus = self.selected.map(|item| (item, self.column));
        let moved = self.last_focus != focus && (focus.is_some() || native_focus_unchanged);
        self.last_focus = focus;
        self.pending_cue.take().or(moved.then_some(Cue::Focus))
    }

    pub fn in_settings(&self) -> bool {
        !matches!(
            self.selected,
            None | Some(
                Item::Controls | Item::Display | Item::Audio | Item::Updates | Item::Game(_)
            )
        )
    }

    pub fn editing_port(&self) -> Option<usize> {
        self.edited_pad.map(|(port, _)| port)
    }

    pub fn has_bindings(&self) -> bool {
        !self.in_audio()
            && !self.in_display()
            && (self.tab == Tab::Desktop || self.edited_pad.is_some() || self.midi_bindings)
    }

    pub fn focus(&mut self, input: &mut Input, item: Option<Item>) {
        if self.watching_output && !matches!(item, Some(Item::Decision(_))) {
            return;
        }
        if self.selected != item {
            self.cancel_output_edit();
            self.audio.cancel_edit();
            input.keyboard.listening = None;
            input.pad_capture = None;
        }
        self.arrow = None;
        self.selected = item;
    }

    fn open(&mut self, tab: Tab) {
        #[cfg(windows)]
        if self.tab == Tab::Guitar {
            self.guitars = Default::default();
        }
        self.tab = tab;
        self.edited_pad = None;
        self.edited_midi = None;
        self.midi_bindings = false;
        self.first = 0;
        self.column = Column::Primary;
        self.selected = Some(Item::Tab(tab));
    }

    pub fn activate(&mut self, input: &mut Input) {
        if input.midi.listening.is_some() {
            return;
        }
        if self.watching_output && !matches!(self.selected, Some(Item::Decision(_))) {
            return;
        }
        if self.selected.is_some() && self.selected != Some(Item::Tab(self.tab)) {
            self.pending_cue = Some(Cue::Select);
        }
        match self.selected {
            Some(Item::Controls) => self.open(Tab::Desktop),
            Some(Item::Updates) => input.updates.open(),
            Some(Item::Game(option)) => input.game_settings.toggle(option),
            Some(Item::Audio) => {
                self.audio = audio::Editor::open(input);
                self.selected = Some(Item::Device(AudioControl::Output));
                self.arrow = None;
            }
            Some(Item::Device(control)) => self.audio.activate(input, control, self.arrow),
            Some(Item::Display) => {
                self.output = input.display.current;
                self.applied_panel = self.output.show_performance;
                input.display.saved = false;
                input.display.failed = false;
                self.arrow = None;
                self.output_tab = OutputTab::initial(input);
                self.selected = Some(Item::Output(self.output_tab.controls(input)[0]));
            }
            Some(Item::Decision(choice)) => input.display.decide(choice, std::time::Instant::now()),
            Some(Item::OutputTab(tab)) => self.output_tab = tab,
            Some(Item::Output(control)) => self.activate_output(input, control),
            Some(Item::Tab(tab)) => {
                if self.tab != tab || tab != Tab::Gamepad {
                    self.open(tab);
                }
                self.validate_device(input);
            }
            Some(Item::Midi(control)) => {
                let forward = self
                    .arrow
                    .filter(|&id| super::midi_arrows::is_arrow(id))
                    .is_none_or(super::display_page::is_forward);
                self.change_midi(input, control, forward);
            }
            #[cfg(windows)]
            Some(Item::Guitar(control)) => self.activate_guitar(control),
            Some(Item::Gamepad(port)) => self.switch_gamepad(input, port),
            Some(Item::Key(group, i)) => {
                if let Some(port) = self.editing_port() {
                    input.pad_capture = Some((port, group, i));
                } else {
                    input.keyboard.listening = Some((group, i, self.column));
                }
            }
            Some(Item::Restore) => {
                if let Some(port) = self.editing_port() {
                    input.lobby.profiles.reset_buttons(port);
                } else {
                    input.keyboard = Default::default();
                    input.lobby.profiles.saved.clear();
                }
                input.controls_changed = true;
            }
            None => {}
        }
    }

    pub fn back(&mut self, input: &mut Input) -> bool {
        if self.in_settings() {
            self.pending_cue = Some(Cue::Back);
        }
        if input.midi.listening.take().is_some()
            || input.pad_capture.take().is_some()
            || input.keyboard.listening.take().is_some()
        {
            return true;
        }
        if !self.in_settings() {
            return false;
        }
        #[cfg(windows)]
        if self.tab == Tab::Guitar && self.guitars.active() {
            self.back_guitar();
            return true;
        }
        if self.watching_output {
            input
                .display
                .decide(crate::display::Decision::Revert, std::time::Instant::now());
            return true;
        }
        if self.in_audio() {
            if !self.audio.cancel_edit() {
                input.microphones.stop_test();
                self.selected = Some(Item::Audio);
            }
        } else if self.in_display() {
            if !self.cancel_output_edit() {
                self.selected = Some(Item::Display);
            }
        } else if self.midi_bindings {
            self.leave_bindings(input);
        } else if self.edited_midi.is_some() && self.midi.inputs.len() > 1 {
            self.leave_midi_editor();
        } else {
            self.selected = Some(Item::Controls);
        }
        true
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
                self.selected = Some(match items.first() {
                    Some(item @ Item::Game(_)) => *item,
                    _ => Item::Controls,
                });
                return true;
            }
            return self.consumed[port] != 0;
        }
        #[cfg(windows)]
        if self.guitars.capturing(input.lobby.profiles.instance(port)) {
            return true;
        }
        if input.midi.listening.is_some() {
            if edge & (Button::Circle as u16 | Button::Start as u16) != 0 {
                input.midi.listening = None;
            }
            return true;
        }
        if let Some((owner, group, index)) = input.pad_capture {
            if owner != port || edge == 0 {
                return true;
            }
            if edge & Button::Start as u16 != 0 {
                input.pad_capture = None;
                self.pending_cue = Some(Cue::Back);
            } else if self.edited_pad == input.lobby.profiles.instance(port).map(|id| (port, id))
                && let Some(layout) = input.lobby.profiles.edit(port)
                && layout.assign(group, index, edge)
            {
                input.controls_changed = true;
                input.pad_capture = None;
                self.pending_cue = Some(Cue::Select);
            }
            return true;
        }
        if edge & Button::Circle as u16 != 0 {
            return self.back(input);
        }
        if input.keyboard.listening.is_some() {
            return true;
        }
        if edge != 0 {
            self.arrow = None;
        }
        if edge & Button::Cross as u16 != 0 {
            self.activate(input);
        } else if self.watching_output {
            self.navigate_confirmation(input, edge);
        } else if let Some(item @ Item::Game(_)) = self.selected {
            if let Some(index) = items.iter().position(|row| *row == item) {
                if edge & up != 0 {
                    self.consumed[port] |= up;
                    self.focus(input, index.checked_sub(1).map(|previous| items[previous]));
                } else if edge & down != 0
                    && let Some(next) = items.get(index + 1)
                {
                    self.focus(input, Some(*next));
                }
            }
        } else if self.selected == Some(Item::Controls) {
            if edge & down != 0 {
                self.focus(
                    input,
                    Some(if input.display.available {
                        Item::Display
                    } else {
                        Item::Audio
                    }),
                );
            } else if edge & up != 0 {
                self.consumed[port] |= up;
                self.focus(input, None);
            }
        } else if self.selected == Some(Item::Updates) {
            if edge & up != 0 {
                self.focus(input, Some(Item::Audio));
            }
        } else if self.selected == Some(Item::Audio) {
            if cfg!(windows) && edge & down != 0 {
                self.focus(input, Some(Item::Updates));
            } else if edge & up != 0 {
                self.focus(
                    input,
                    Some(if input.display.available {
                        Item::Display
                    } else {
                        Item::Controls
                    }),
                );
            }
        } else if self.in_audio() {
            self.navigate_audio(input, edge, items);
        } else if self.selected == Some(Item::Display) {
            if edge & down != 0 {
                self.focus(input, Some(Item::Audio));
            } else if edge & up != 0 {
                self.focus(input, Some(Item::Controls));
            }
        } else if self.in_display() {
            self.navigate_display(input, edge, items);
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
