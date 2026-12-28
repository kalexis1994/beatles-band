//! Native BandButtons paired with projected selector arrows and a checkbox.
use super::{
    Item, Navigation,
    navigation::AudioControl,
    page::{Label, Role},
};
use crate::Input;

// BandButton accepts up to 127 UTF-8 bytes. Preserve the suffix on long
// device names because it often distinguishes otherwise identical ports.
fn device_caption(name: &str, fallback: &str) -> String {
    let clean = name.chars().filter(|c| !c.is_control()).collect::<String>();
    let name = clean.trim();
    let count = name.chars().count();
    if count == 0 {
        return fallback.to_owned();
    }
    if count <= 31 {
        return name.to_owned();
    }
    name.chars()
        .take(18)
        .chain("...".chars())
        .chain(name.chars().skip(count - 10))
        .collect()
}

pub(super) fn compose(input: &Input, nav: &Navigation, rows: Vec<(Item, String)>) -> Vec<Label> {
    let labels = &input.labels;
    let draft = &nav.audio.draft;
    let mut page = vec![Label::new(
        Role::Heading,
        labels.pc_audio.to_string(),
        0.,
        -4.05,
        false,
    )];
    for (item, caption) in rows {
        let Item::Device(control) = item else {
            continue;
        };
        let volume;
        let (row, value) = match control {
            AudioControl::Output => (
                -2.15,
                Some(match &draft.output {
                    None => labels.pc_system_output.as_ref(),
                    Some(key) => nav
                        .audio
                        .outputs
                        .devices
                        .iter()
                        .find(|(k, _)| k == key)
                        .map_or(labels.pc_unavailable.as_ref(), |(_, name)| name.as_str()),
                }),
            ),
            AudioControl::Microphone => (
                0.18,
                Some(match draft.microphone {
                    None if input.lobby.microphones.available().is_empty() => {
                        labels.pc_no_mic.as_ref()
                    }
                    None => labels.pc_auto_mic.as_ref(),
                    Some(key) => input
                        .lobby
                        .microphones
                        .available()
                        .iter()
                        .find(|e| e.id.0 == key)
                        .map_or(labels.pc_unavailable.as_ref(), |e| e.name.as_str()),
                }),
            ),
            AudioControl::Test => (2.0, None),
            AudioControl::Volume => {
                let Some(id) = nav.audio.endpoint(input) else {
                    continue;
                };
                volume = format!("{}%", draft.volume(id));
                (3.35, Some(volume.as_str()))
            }
            AudioControl::Monitor => (4.75, None),
            AudioControl::Apply => (6.65, None),
        };
        let selected = nav.selected == Some(item);
        let editing = selected && nav.audio.editing.is_some();
        page.push(Label::new(
            Role::Button(item),
            caption,
            0.,
            row,
            selected && !editing,
        ));
        if let Some(name) = value {
            let text = device_caption(name, &labels.pc_unavailable);
            page.push(Label::new(
                Role::Caption,
                text,
                super::display_page::VALUE,
                row,
                editing,
            ));
        }
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn device_labels_fit_guest_buffers_and_retain_the_device_suffix() {
        let name = device_caption(&format!("{} - USB 3", "🎤".repeat(64)), "N/A");
        assert!(name.len() < 128 && name.ends_with("USB 3"));
        assert_eq!(device_caption("  \n", "N/A"), "N/A");
        assert_eq!(device_caption(" Speakers\n", "N/A"), "Speakers");
    }
}
