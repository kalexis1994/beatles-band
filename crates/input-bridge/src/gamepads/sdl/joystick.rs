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
// SAFETY: joystick queries and close are thread-safe and serialized by GAMEPADS.
unsafe impl Send for Joystick {}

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

// Native frame diagnostics share stderr. Format the entire record first so
// the instance ID and profile cannot be split across separate log writes.
fn write_profile(mut output: impl std::io::Write, id: u32, identity: &str) -> std::io::Result<()> {
    output.write_all(format!("[guitar] id={id} profile={identity}\n").as_bytes())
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
        let _ = write_profile(std::io::stderr(), id.0, &identity);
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

use super::super::{generic_guitar::learning::Learner, guitar_setup::Device};

pub(in crate::gamepads) fn guid(id: u32) -> [u8; 16] {
    // SAFETY: a stale ID returns zero, excluded during discovery.
    unsafe { SDL_GetJoystickGUIDForID(SDL_JoystickID(id)).data }
}

pub(in crate::gamepads) fn candidates(profiles: &Profiles) -> Vec<Device> {
    super::joystick_ids(|_| true)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| {
            let key = guid(id);
            let instance = SDL_JoystickID(id);
            let configured = profiles.find(key).is_some();
            if key == [0; 16]
                || super::drum_slot(instance).is_some()
                || (!configured && super::instrument_hid::receiver(instance).is_some())
            {
                return None;
            }
            // SAFETY: copy the temporary SDL string before the next query.
            let name = unsafe {
                let name = SDL_GetJoystickNameForID(instance);
                if name.is_null() {
                    return None;
                }
                std::ffi::CStr::from_ptr(name)
                    .to_string_lossy()
                    .chars()
                    .filter(|c| !c.is_control() && *c != '%')
                    .take(30)
                    .collect::<String>()
            };
            let name = if name.trim().is_empty() {
                format!("USB {id}")
            } else {
                name
            };
            Some(Device {
                id,
                name,
                configured,
            })
        })
        .collect()
}

pub(in crate::gamepads) struct Monitor {
    pub id: u32,
    pub learner: Learner,
    device: Joystick,
}

impl Monitor {
    pub fn open(id: u32) -> Option<Self> {
        // SAFETY: the monitor owns this reference independently from gameplay.
        let device = Joystick(NonNull::new(unsafe {
            SDL_OpenJoystick(SDL_JoystickID(id))
        })?);
        let raw = device.0.as_ptr();
        // SAFETY: only expose indices representable by the profile schema.
        let (buttons, hats, axes) = unsafe {
            (
                SDL_GetNumJoystickButtons(raw),
                SDL_GetNumJoystickHats(raw),
                SDL_GetNumJoystickAxes(raw),
            )
        };
        if !(5..=256).contains(&buttons) || !(0..=256).contains(&hats) || !(0..=256).contains(&axes)
        {
            return None;
        }
        // Refresh newly opened raw devices before calibrating the rest position.
        super::update();
        let mut learner = Learner::new(&device, buttons as usize, hats as usize, axes as usize);
        learner.sample(&device);
        Some(Self {
            id,
            learner,
            device,
        })
    }

    pub fn sample(&mut self) -> bool {
        // SAFETY: the reference remains open across disconnection.
        if !unsafe { SDL_JoystickConnected(self.device.0.as_ptr()) } {
            return false;
        }
        self.learner.sample(&self.device);
        true
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn one_write_includes_the_whole_profile_record() -> std::io::Result<()> {
        #[derive(Default)]
        struct Writes(Vec<Vec<u8>>);
        impl std::io::Write for Writes {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.push(bytes.to_vec());
                Ok(bytes.len())
            }

            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut writes = Writes::default();
        super::write_profile(&mut writes, 42, "five-fret:example")?;
        assert_eq!(
            writes.0,
            [b"[guitar] id=42 profile=five-fret:example\n".to_vec()]
        );
        Ok(())
    }
}
