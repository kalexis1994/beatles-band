use super::*;

impl Navigation {
    pub fn rows(&self, input: &Input) -> Vec<(Item, String)> {
        let labels = &input.labels;
        if !self.in_settings() {
            let mut entries = vec![(Item::Controls, labels.pc_controls.to_string())];
            if input.display.available {
                entries.push((Item::Display, labels.pc_display.to_string()));
            }
            entries.push((Item::Audio, labels.pc_audio.to_string()));
            if cfg!(windows) {
                entries.push((Item::Updates, labels.pc_updates.to_string()));
            }
            return entries;
        }
        if self.in_audio() {
            return self.audio.rows(input);
        }
        if self.in_display() {
            return self.display_rows(input);
        }
        let mut rows = vec![
            (
                Item::Tab(Tab::Desktop),
                labels.pc_keyboard_mouse.to_string(),
            ),
            (Item::Tab(Tab::Gamepad), labels.pc_gamepad_tab.to_string()),
            (Item::Tab(Tab::Midi), "MIDI".into()),
            #[cfg(windows)]
            (Item::Tab(Tab::Guitar), labels.guitar.to_string()),
        ];
        #[cfg(windows)]
        if self.tab == Tab::Guitar {
            self.guitars.rows(labels, &mut rows);
            return rows;
        }
        if self.tab == Tab::Gamepad {
            if self.edited_pad.is_none() {
                return rows;
            }
            let pads = Self::gamepads(input);
            if pads.len() > 1 {
                for (port, _) in pads {
                    rows.push((
                        Item::Gamepad(port),
                        format!("{} {port}", Self::family_name(input, port)),
                    ));
                }
            }
        }
        if self.tab == Tab::Midi {
            self.midi_rows(input, &mut rows);
            return rows;
        }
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
