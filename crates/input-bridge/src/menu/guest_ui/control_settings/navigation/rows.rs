use super::*;
use crate::{binding_grid::VISIBLE, controller_profiles::Family};
impl Navigation {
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
        if self.has_bindings() {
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
            let mut icon_rows = Vec::new();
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
                    Item::Gamepad(port),
                    format!("{} {port}   -   {detected}", labels.pc_gamepad),
                ));
                icon_rows.push((
                    Item::Icons(port),
                    format!("{} {port} ({detected})     -     {mode}", labels.pc_gamepad),
                ));
            }
            rows.extend(icon_rows);
        }
        let caption = if self.edited_pad.is_some() {
            &labels.pc_reset_pad
        } else {
            &labels.pc_restore
        };
        rows.push((Item::Restore, caption.to_string()));
        rows
    }
}
