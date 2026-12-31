//! The shader cache key carries the actual glyphs, not a mutable port index.
//! A translation running after a disconnect still sees the original legend.
use crate::{Input, instrument_menu::pad_code};
use input_prompts::{
    controls::{Button, Device},
    symbols::CELL_COUNT,
};

const CUSTOM: u64 = 1 << 63;
const ACTIONS: [Button; 6] = [
    Button::Cross,
    Button::Circle,
    Button::Square,
    Button::Triangle,
    Button::Start,
    Button::Select,
];

fn pack(hint: impl Fn(Button) -> Option<u16>) -> u64 {
    ACTIONS
        .into_iter()
        .enumerate()
        .fold(CUSTOM, |key, (index, button)| {
            key | (u64::from(hint(button).unwrap_or(0)) << (index * 10))
        })
}

pub(super) fn profile(input: &Input) -> Option<u64> {
    let port = input.lobby.shared_port().or(input.last_controller)?;
    if input.setup.view().is_some() || port == 0 {
        return None;
    }
    if input.lobby.midi_sources.get(port)?.is_some() {
        return Some(pack(|button| input.lobby.midi_prompt(port, button)));
    }
    let mapping = input.lobby.physical_menu(port)?;
    let mut key = pack(|button| mapping.hint(button));
    // The seventh command can only be a dedicated physical bumper.
    if let Some(code) = mapping.hint(Button::RightBumper) {
        let dualsense = code == pad_code(Device::DualSense, Button::RightBumper as u16);
        key |= if dualsense { 2 << 60 } else { 1 << 60 };
    }
    Some(key)
}

pub(super) fn cells(profile: u64) -> Option<[String; CELL_COUNT]> {
    if !matches!(profile >> 60, 8..=10) {
        return None;
    }
    let names: [String; 6] = std::array::from_fn(|index| {
        let code = ((profile >> (index * 10)) & 1023) as u16;
        format!("mapped-{code}")
    });
    // The native font has three copies of the four face commands.
    Some(std::array::from_fn(|cell| match cell {
        0..=11 => names[cell % 4].clone(),
        12 if profile >> 60 == 9 => "xbox-RB".to_owned(),
        12 if profile >> 60 == 10 => "pad-R1".to_owned(),
        13 => names[4].clone(),
        15 => names[5].clone(),
        14 => "instrument-pedal".to_owned(),
        16 => "instrument-mic".to_owned(),
        _ => "mapped-0".to_owned(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_guitar_styles_fit_the_native_legend_and_survive_player_changes() {
        use band_lobby::DeviceKind;
        use input_prompts::guitar::Style;
        let mut input = Input::default();
        let mut keys = Vec::new();
        input.lobby.connection(1, Some(DeviceKind::Guitar));
        input.last_controller = Some(1);
        for style in Style::ALL {
            input.lobby.profiles.guitars[1] = Some(style);
            let key = profile(&input).unwrap();
            assert!(!keys.contains(&key));
            keys.push(key);
            let names = cells(key).unwrap();
            assert_eq!(names[0], format!("mapped-{}", style.code(0).unwrap()));
            assert!(
                super::super::shader::program(names.each_ref().map(String::as_str), None).is_some(),
                "{style:?}"
            );
        }
        input.lobby.profiles.disconnect(1);
        assert!(input.lobby.profiles.guitars[1].is_none());
        assert_eq!(cells(keys[0]).unwrap()[0], "mapped-800");
    }
    #[test]
    fn the_key_preserves_each_dynamic_binding_and_deduplicates_guest_families() {
        let id = pack(|button| {
            ACTIONS
                .iter()
                .position(|&value| value == button)
                .map(|i| [700, 701, 2, 127, 708, 193][i])
        });
        let names = cells(id).unwrap();
        assert_eq!(names[0], "mapped-700");
        assert_eq!(&names[4..8], &names[..4]);
        assert_eq!(names[13], "mapped-708");
        assert_eq!(names[15], "mapped-193");
        assert!(
            super::super::shader::program(names.each_ref().map(String::as_str), None).is_some()
        );
        assert!(cells(5).is_none());
        assert_ne!(id, pack(|_| Some(700)));
    }
}
