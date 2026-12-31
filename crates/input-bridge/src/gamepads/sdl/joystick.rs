//! Own one SDL joystick reference for each explicitly mapped five-fret device.
use super::super::generic_guitar::{Controls, Mapping, Profiles};
use crate::guitar::Player;
use sdl3_sys::everything::*;
use std::{ptr::NonNull, time::Instant};

pub(super) fn mapping(id: SDL_JoystickID, profiles: &Profiles) -> Option<Mapping> {
    // SAFETY: SDL returns a zero GUID for a removed joystick. Profiles reject it.
    profiles.find(unsafe { SDL_GetJoystickGUIDForID(id) }.data)
}

struct Joystick(NonNull<SDL_Joystick>);

impl Drop for Joystick {
    fn drop(&mut self) {
        // SAFETY: one reference per successful open, including validation failures.
        unsafe { SDL_CloseJoystick(self.0.as_ptr()) }
    }
}

// SAFETY: the controller registry serializes reads with close. Mapping
// validation checks every index against this open instance before sampling.
impl Controls for Joystick {
    fn axis(&self, index: u8) -> i16 {
        unsafe { SDL_GetJoystickAxis(self.0.as_ptr(), index.into()) }
    }
    fn button(&self, index: u8) -> bool {
        unsafe { SDL_GetJoystickButton(self.0.as_ptr(), index.into()) }
    }
    fn hat(&self, index: u8) -> u8 {
        unsafe { SDL_GetJoystickHat(self.0.as_ptr(), index.into()) }
    }
}

pub(super) struct Guitar {
    device: Joystick,
    mapping: Mapping,
    pub player: Player,
    pub identity: std::sync::Arc<str>,
}

impl Guitar {
    pub fn open(id: SDL_JoystickID, mapping: Mapping) -> Option<Self> {
        // SAFETY: SDL validates the instance ID. The new reference is owned
        // until the registry drops this controller before subsystem shutdown.
        let device = Joystick(NonNull::new(unsafe { SDL_OpenJoystick(id) })?);
        let raw = device.0.as_ptr();
        // SAFETY: all queries use the same live joystick reference.
        let (guid, validation) = unsafe {
            (
                SDL_GetJoystickGUID(raw).data,
                mapping.validate(
                    SDL_GetNumJoystickButtons(raw),
                    SDL_GetNumJoystickHats(raw),
                    SDL_GetNumJoystickAxes(raw),
                ),
            )
        };
        let identity = format!("five-fret:{:032x}", u128::from_be_bytes(guid));
        if let Err(error) = validation {
            eprintln!("[guitar] Ignoring {identity}: {error}");
            return None;
        }
        let mut player = Player::default();
        mapping.sample(&device, &mut player, Instant::now());
        eprintln!("[guitar] id={} profile={identity}", id.0);
        Some(Self {
            device,
            mapping,
            player,
            identity: identity.into(),
        })
    }

    pub fn connected(&self) -> bool {
        // SAFETY: disconnection does not release our open reference.
        unsafe { SDL_JoystickConnected(self.device.0.as_ptr()) }
    }

    pub fn sample(&mut self, now: Instant) {
        if self.connected() {
            self.mapping.sample(&self.device, &mut self.player, now);
        } else {
            self.player = Player::default();
        }
    }
}
