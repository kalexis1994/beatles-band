//! Matchmaking slots fire availability effects while the game constructs
//! the panel, before the first pad poll can bind the new scene. Resolve
//! those effects from their current owner, never from a previous panel.
use super::{Directory, LABEL, Memory, lighting, word};

pub(super) fn owned(memory: &Memory<'_>, object: u32) -> Option<bool> {
    let header = memory.read::<32>(object)?;
    if word(&header, 0)? != lighting::UI_TRIGGER || word(&header, 12)? != object {
        return None;
    }
    let owner = word(&header, 28)?;
    let name = memory.read::<32>(word(&header, 24)?)?;
    let name = name.split(|&c| c == 0).next()?;
    match name {
        b"instrument_icon_enabled.trg" | b"instrument_icon_disabled.trg" => {
            let panel = Directory::read(memory, owner)?;
            panel.component(memory, "slot_instrument_icon.lbl", LABEL)?;
            Some(
                panel
                    .entries
                    .iter()
                    .any(|(key, address)| key.as_bytes() == name && *address == object),
            )
        }
        _ if name.starts_with(b"match_slot0") => {
            let lights = lighting::Lighting::from_directory(memory, owner)?;
            Some(lights.contains_trigger(object))
        }
        _ => Some(false),
    }
}
