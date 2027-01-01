//! SDL owns discovery and assignment. Read the original XInput fields before
//! gamepad axis normalization can discard packed velocities or pedal flags.
#[cfg(test)]
mod tests;
#[allow(unsafe_code)]
mod windows;

use super::instrument_reader::Reader;
use crate::{
    guitar_hero_drums::Model as Hero,
    rock_band_drums::Model as Rock,
    usb_drums::{Model, Player},
};
use std::{
    sync::mpsc::RecvTimeoutError,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::Input::XboxController::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Slot(u32);

impl Slot {
    // SDL 3.4's Windows XInput backend identifies the user in the device
    // path. A joystick instance, player number or enumeration index cannot
    // substitute for it, especially when wireless receivers have empty slots.
    pub fn from_path(path: &[u8]) -> Option<Self> {
        let [digit @ b'0'..=b'9'] = path.strip_prefix(b"XInput#")? else {
            return None;
        };
        let slot = u32::from(digit - b'0');
        (slot < XUSER_MAX_COUNT).then_some(Self(slot))
    }

    pub fn open(self) -> Option<(Model, Reader<Player>)> {
        let model = identify(&self.capabilities()?)?;
        let mut player = Player::new(model);
        let mut sampler = Sampler::default();
        if !sampler.accept(&mut player, self.state()?, Instant::now()) {
            return None;
        }
        let reader = Reader::spawn("xinput-drums", player, move |shared, quit| {
            let mut checked = Instant::now();
            while matches!(
                quit.recv_timeout(Duration::from_millis(2)),
                Err(RecvTimeoutError::Timeout)
            ) {
                // Windows can reuse a wireless slot before SDL sees a removal.
                if checked.elapsed() >= Duration::from_millis(500) {
                    if self.capabilities().as_ref().and_then(identify) != Some(model) {
                        break;
                    }
                    checked = Instant::now();
                }
                let Some(state) = self.state() else { break };
                if sampler.last == Some(state.dwPacketNumber) {
                    continue;
                }
                let Ok(mut player) = shared.lock() else { break };
                if !sampler.accept(&mut player, state, Instant::now()) {
                    break;
                }
            }
        })?;
        Some((model, reader))
    }
}

fn identify(caps: &XINPUT_CAPABILITIES) -> Option<Model> {
    if caps.Type != XINPUT_DEVTYPE_GAMEPAD || caps.SubType != XINPUT_DEVSUBTYPE_DRUM_KIT {
        return None;
    }
    // XInput uses subtype 8 for both families. Inspect capability masks,
    // never the current readings of an idle controller.
    let pad = caps.Gamepad;
    let no_axes = pad.bLeftTrigger == 0
        && pad.bRightTrigger == 0
        && [pad.sThumbLX, pad.sThumbLY, pad.sThumbRX, pad.sThumbRY] == [0; 4];
    Some(if caps.Flags & XINPUT_CAPS_FFB_SUPPORTED != 0 {
        Model::RockBand(Some(Rock::Rb2))
    } else if no_axes {
        Model::RockBand(Some(Rock::Rb1))
    } else {
        // Confirm the Guitar Hero left-stick marker on the first report.
        Model::GuitarHero(Hero::Xbox360)
    })
}

#[derive(Default)]
struct Sampler {
    last: Option<u32>,
}

impl Sampler {
    fn accept(&mut self, player: &mut Player, state: XINPUT_STATE, at: Instant) -> bool {
        if self.last == Some(state.dwPacketNumber) {
            return true;
        }
        let pad = state.Gamepad;
        let mut bytes = [0u8; 12];
        bytes[..2].copy_from_slice(&pad.wButtons.to_le_bytes());
        bytes[2] = pad.bLeftTrigger;
        bytes[3] = pad.bRightTrigger;
        let axes = [pad.sThumbLX, pad.sThumbLY, pad.sThumbRX, pad.sThumbRY];
        for (field, axis) in bytes[4..].chunks_exact_mut(2).zip(axes) {
            field.copy_from_slice(&axis.to_le_bytes());
        }
        if !player.push_xinput(&bytes, at) {
            return false;
        }
        self.last = Some(state.dwPacketNumber);
        true
    }
}
