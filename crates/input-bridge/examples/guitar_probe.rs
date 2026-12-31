//! List joystick GUIDs or inspect one input device without starting the game.
#[cfg(not(windows))]
fn main() {
    eprintln!("The SDL3 guitar probe currently requires Windows.");
}

#[cfg(windows)]
fn main() -> Result<(), String> {
    let selected = std::env::args()
        .nth(1)
        .map(|arg| {
            arg.parse::<usize>()
                .map_err(|_| "Expected a device number".to_string())
        })
        .transpose()?;
    let session = joystick::Session::start()?;
    let devices = session.list()?;
    if devices.is_empty() {
        println!("No joysticks found.");
    }
    for (index, device) in devices.iter().enumerate() {
        println!("{index}  {}", device.description());
    }
    if let Some(index) = selected {
        let device = devices.get(index).ok_or("Device number outside the list")?;
        println!("Move one control at a time. Press Ctrl+C to stop.");
        device.monitor()?;
    }
    Ok(())
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod joystick {
    use sdl3_sys::everything::*;
    use std::{ffi::CStr, ptr::NonNull, time::Duration};

    pub struct Session;
    pub struct Device<'a> {
        id: SDL_JoystickID,
        _session: &'a Session,
    }

    impl Session {
        pub fn start() -> Result<Self, String> {
            // SAFETY: this standalone tool initializes and stops SDL on the main thread.
            unsafe {
                if !SDL_InitSubSystem(SDL_INIT_GAMEPAD) {
                    return Err("SDL initialization failed".into());
                }
                SDL_SetGamepadEventsEnabled(false);
                SDL_SetJoystickEventsEnabled(false);
                SDL_UpdateGamepads();
            }
            Ok(Self)
        }

        pub fn list(&self) -> Result<Vec<Device<'_>>, String> {
            let mut count = 0;
            // SAFETY: SDL owns the ID array until SDL_free. Devices retain a
            // copy of each ID and cannot outlive the initialized subsystem.
            unsafe {
                let ids = NonNull::new(SDL_GetJoysticks(&mut count))
                    .ok_or("Cannot enumerate joysticks")?;
                let devices = std::slice::from_raw_parts(ids.as_ptr(), count.max(0) as usize)
                    .iter()
                    .map(|&id| Device { id, _session: self })
                    .collect();
                SDL_free(ids.as_ptr().cast());
                Ok(devices)
            }
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            // SAFETY: all devices and open handles have left scope.
            unsafe { SDL_QuitSubSystem(SDL_INIT_GAMEPAD) }
        }
    }

    impl Device<'_> {
        pub fn description(&self) -> String {
            // SAFETY: SDL validates the ID. Use the temporary name before any further SDL calls.
            unsafe {
                let guid = u128::from_be_bytes(SDL_GetJoystickGUIDForID(self.id).data);
                let name = SDL_GetJoystickNameForID(self.id);
                if name.is_null() {
                    return format!("{guid:032x}  (unnamed)");
                }
                format!("{guid:032x}  {}", CStr::from_ptr(name).to_string_lossy())
            }
        }

        pub fn monitor(&self) -> Result<(), String> {
            // SAFETY: the open reference remains valid across removal. All
            // indices come from this open joystick, which is closed exactly once.
            unsafe {
                let pad = SDL_OpenJoystick(self.id);
                if pad.is_null() {
                    return Err("Cannot open joystick".into());
                }
                let buttons = SDL_GetNumJoystickButtons(pad);
                let axes = SDL_GetNumJoystickAxes(pad);
                let hats = SDL_GetNumJoystickHats(pad);
                let mut previous = None;
                while SDL_JoystickConnected(pad) {
                    SDL_UpdateGamepads();
                    let pressed: Vec<_> = (0..buttons)
                        .filter(|&i| SDL_GetJoystickButton(pad, i))
                        .collect();
                    let directions: Vec<_> =
                        (0..hats).map(|i| SDL_GetJoystickHat(pad, i)).collect();
                    let values: Vec<_> = (0..axes).map(|i| SDL_GetJoystickAxis(pad, i)).collect();
                    let state = (pressed, directions, values);
                    if previous.as_ref() != Some(&state) {
                        println!(
                            "buttons={:?} hats={:?} axes={:?}",
                            state.0, state.1, state.2
                        );
                        previous = Some(state);
                    }
                    std::thread::sleep(Duration::from_millis(16));
                }
                SDL_CloseJoystick(pad);
            }
            Ok(())
        }
    }
}
