//! PS3Recomp pad callbacks. Only a fresh desktop poll can consume queued
//! desktop gestures. Physical reports update the glyph source independently.
// SAFETY: export names match native/input_bridge.h. The guest pointer is
// borrowed by Poll only until the callback returns on the PPU thread.
use crate::{desktop, instrument, local_lobby, menu, state};

#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "C" fn band_sdl_controller_type(port: u32, kind: u32, vendor: u16) {
    if (1..local_lobby::PORT_COUNT).contains(&(port as usize)) {
        let family = crate::controller_profiles::Family::from_sdl2(kind, vendor);
        state().lobby.profiles.identify(port as usize, family);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn band_pad_connection(
    port: u32,
    connected: bool,
    class: u32,
) -> instrument::Peripheral {
    use band_lobby::DeviceKind;
    let port = port as usize;
    if port >= local_lobby::PORT_COUNT {
        return instrument::Instrument::Gamepad.peripheral();
    }
    #[cfg(windows)]
    let physical = connected.then(|| crate::gamepads::identity(port)).flatten();
    #[cfg(windows)]
    let class = match physical.as_ref() {
        Some(pad) if pad.drums.is_some() => 2,
        Some(pad) if pad.guitar.is_some() => 1,
        _ => class,
    };
    let kind = match (port, class) {
        (0, _) => DeviceKind::KeyboardMouse,
        (_, 1) => DeviceKind::Guitar,
        (_, 2) => DeviceKind::Drums,
        _ => DeviceKind::Gamepad,
    };
    #[cfg(windows)]
    let detected = physical
        .as_ref()
        .map(|pad| (pad.id, pad.key.clone(), pad.family));
    #[cfg(not(windows))]
    let detected: Option<(u32, std::sync::Arc<str>, crate::controller_profiles::Family)> = None;
    #[cfg(windows)]
    let midi = connected.then(|| crate::gamepads::midi_key(port)).flatten();
    #[cfg(not(windows))]
    let midi: Option<std::sync::Arc<str>> = None;
    let mut input = state();
    if port != 0 {
        let replaced = input.lobby.midi_sources[port] != midi;
        let profiles = &mut input.lobby.profiles;
        let previous = profiles.instance(port);
        #[cfg(windows)]
        {
            profiles.guitars[port] = physical.as_ref().and_then(|pad| pad.guitar);
            profiles.drums[port] = physical.as_ref().and_then(|pad| pad.drums);
        }
        if !connected || midi.is_some() {
            profiles.disconnect(port);
        } else if let Some((id, key, family)) = detected {
            profiles.connect(port, id, &key);
            profiles.identify(port, family);
        } else if previous != Some(0) {
            profiles.connect(port, 0, &format!("fallback:{port}"));
            #[cfg(windows)]
            profiles.identify(port, crate::controller_profiles::Family::Xbox);
        }
        if replaced || previous != profiles.instance(port) {
            if input.last_controller == Some(port) {
                input.last_controller = None;
            }
            if input.pad_capture.is_some_and(|(owner, _, _)| owner == port) {
                input.pad_capture = None;
            }
            input.controller_buttons[port] = 0;
            input.menu_presses[port] = Default::default();
            input.menu_sticks[port] = Default::default();
            input.routed_reports[port] = None;
        }
    }
    if !connected {
        input.menu_sticks[port] = Default::default();
        input.controller_buttons[port] = 0;
        input.routed_reports[port] = None;
    }
    if let Some(key) = midi {
        let profile = input
            .midi_profiles
            .get(key.as_ref())
            .copied()
            .unwrap_or_default();
        let number = input.midi.number(&key).unwrap_or(port);
        input.lobby.midi_connection(port, key, profile, number);
    } else {
        input.lobby.connection(port, connected.then_some(kind));
    }
    let default = if port == 0 {
        *instrument::PLAYER_ONE
    } else if kind == DeviceKind::Drums {
        instrument::Instrument::Drums
    } else {
        instrument::Instrument::Guitar
    };
    input.lobby.instrument(port, default).peripheral()
}

/// The selector consumes physical input and emits digital commands only.
/// The SDK must also neutralize axes and pressure in the same packet.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ControllerReport {
    buttons: u16,
    digital_only: u8,
    center_left: u8,
    override_right_x: u8,
    right_x: u8,
    override_right_y: u8,
    right_y: u8,
}

impl ControllerReport {
    pub(crate) fn pickup(self) -> Option<u8> {
        #[cfg(windows)]
        if self.override_right_y != 0 {
            return crate::guitar::licensed::PICKUPS
                .iter()
                .position(|&value| value == self.right_y)
                .map(|index| index as u8);
        }
        None
    }

    fn physical(buttons: u16) -> Self {
        Self {
            buttons,
            digital_only: 0,
            center_left: 0,
            override_right_x: 0,
            right_x: 128,
            override_right_y: 0,
            right_y: 128,
        }
    }
}

/// A drain read exposes the previous routed buttons without processing an
/// input edge, consuming a queued tap or running a guest callback twice.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn band_route_pad(
    port: u32,
    buttons: u16,
    left_x: u8,
    left_y: u8,
    fresh: bool,
    base: *mut u8,
    call: menu::GuestCall,
) -> ControllerReport {
    let index = port as usize;
    if index >= local_lobby::PORT_COUNT {
        return ControllerReport::physical(buttons);
    }
    if !fresh {
        return state().routed_reports[index].unwrap_or(ControllerReport::physical(buttons));
    }
    let routed = if port == 0 {
        ControllerReport::physical(desktop_buttons(buttons, base, call))
    } else {
        controller_buttons(port, buttons, [left_x, left_y], base, call)
    };
    state().routed_reports[index] = Some(routed);
    routed
}

fn controller_buttons(
    port: u32,
    buttons: u16,
    left: [u8; 2],
    base: *mut u8,
    call: menu::GuestCall,
) -> ControllerReport {
    // A live report can arrive before the guest refreshes its peripheral list.
    let mut input = state();
    let index = port as usize;
    #[cfg(windows)]
    let (detected, guitar, buttons) = {
        let playing = input.menu.playing() && input.lobby.active().is_none();
        match crate::gamepads::fresh_input(index, input.drums.targets[index], playing) {
            Some(pad) => {
                let buttons = if let Some((hits, paired)) = pad.drums {
                    input.lobby.profiles.drums[index] = Some(paired);
                    hits
                } else {
                    pad.guitar.map_or(buttons, |frame| frame.buttons)
                };
                (Some(pad.family), pad.guitar, buttons)
            }
            None => (None, None, buttons),
        }
    };
    #[cfg(windows)]
    let guitar_whammy = guitar.map(|frame| frame.whammy);
    #[cfg(not(windows))]
    let guitar_whammy = None;
    let midi = input.lobby.midi_sources[index].clone().map(|source| {
        input.poll_midi();
        let targets = input.drums.targets[index];
        input.midi.report_for(&source, targets)
    });
    let buttons = midi.map_or(buttons, |report| report.buttons);
    let buttons = input.intro.filter_start(index, buttons);
    let navigate = midi.is_none() && input.uses_menu_stick(index);
    let buttons = if navigate {
        input.menu_sticks[index].buttons(left, buttons, std::time::Instant::now())
    } else {
        input.menu_sticks[index] = Default::default();
        buttons
    };
    let selecting = input.lobby.active().is_some();
    let buttons = if midi.is_none()
        && !input.menu.playing()
        && input.pad_capture.is_none()
        && input.setup.view().is_none()
    {
        let mapping = input.lobby.physical_menu(index);
        input.menu_presses[index].translate(buttons, mapping, selecting)
    } else {
        input.menu_presses[index] = Default::default();
        buttons
    };
    let previous = &mut input.controller_buttons[index];
    let pressed = buttons & !*previous;
    *previous = buttons;
    let setup_handled = input.setup.controller(port as usize, buttons);
    if pressed != 0 && !selecting {
        #[cfg(windows)]
        if let Some(family) = detected {
            input.lobby.profiles.identify(port as usize, family);
        }
        input.last_controller = Some(index);
        input.controls.active = input.lobby.prompt_source(index);
        input.menu.controller_pressed();
    }
    if setup_handled {
        return ControllerReport {
            buttons: 0,
            digital_only: 1,
            center_left: 1,
            ..ControllerReport::physical(0)
        };
    }
    if let Some((report, action)) = input.lobby.part_input(port as usize, buttons) {
        drop(input);
        menu::Poll::new(base, call).dispatch(action);
        return ControllerReport {
            center_left: u8::from(navigate),
            ..ControllerReport::physical(report)
        };
    }
    let buttons = input.lobby.route(port as usize, buttons);
    let playing = midi.is_none() && !selecting && input.menu.playing();
    let buttons = if playing && input.lobby.profiles.drums[index].is_none() {
        input.gameplay_buttons(port as usize, buttons)
    } else {
        buttons
    };
    if selecting && pressed != 0 && (buttons != 0 || input.lobby.player(port as usize).is_some()) {
        input.last_controller = Some(index);
        input.controls.active = input.lobby.prompt_source(index);
    }
    drop(input);
    if menu::Poll::new(base, call).settings_input(port as usize, buttons) {
        return ControllerReport {
            buttons: 0,
            digital_only: 1,
            center_left: 1,
            ..ControllerReport::physical(0)
        };
    }
    // BLES00532's ps3_rb2_guitar uses traditional_whammy_val. Right X
    // spans the full unsigned byte from released (0) to pressed (255).
    // Apply performance-only buttons after menu, lobby and remapping logic.
    #[cfg(windows)]
    let (buttons, pickup) = guitar.map_or((buttons, None), |frame| frame.route(buttons, playing));
    #[cfg(not(windows))]
    let pickup: Option<u8> = None;
    #[cfg(all(windows, feature = "song-benchmark"))]
    if playing && port == 1 {
        crate::gamepads::trial::effects::trace_pad(buttons, pickup);
    }
    let whammy = midi.and_then(|report| report.whammy).or(guitar_whammy);
    ControllerReport {
        buttons,
        override_right_x: u8::from(whammy.is_some()),
        right_x: whammy.unwrap_or(128),
        override_right_y: u8::from(pickup.is_some()),
        right_y: pickup.unwrap_or(128),
        digital_only: u8::from(selecting),
        center_left: u8::from(navigate),
    }
}

fn desktop_buttons(buttons: u16, guest_base: *mut u8, call: menu::GuestCall) -> u16 {
    let poll = menu::Poll::new(guest_base, call);
    let layout = poll.snapshot();
    let buttons = {
        let mut input = state();
        let buttons = input.intro.filter_start(0, buttons);
        if let Some(report) = input.intro.report(std::time::Instant::now()) {
            return report;
        }
        buttons
    };
    if let Some(report) = crate::first_run::desktop_report() {
        return report;
    }
    let action = {
        let mut input = state();
        let profile = input.lobby.instrument(0, *instrument::PLAYER_ONE);
        let context = if input.lobby.active().is_some() {
            desktop::Context::SelectingRole
        } else {
            desktop::Context::for_screen(profile, layout.playing())
        };
        input.set_context(context);
        input.menu.publish(layout);
        let report = input
            .controls
            .read_report(buttons, input_prompts::controls::Device::Keyboard);
        if report != 0 {
            input.last_controller = None;
        }
        input.poll_midi();
        #[cfg(windows)]
        let report = report | input.drum_buttons();
        if let Some((report, action)) = input.lobby.part_input(0, report) {
            drop(input);
            poll.dispatch(action);
            return report;
        }
        drop(input);
        if poll.settings_input(0, report) && report != 0 {
            state().menu.cancel();
            return 0;
        }
        let mut input = state();
        if report == 0 {
            input.menu.read()
        } else {
            input.menu.cancel();
            return input.lobby.route(0, report);
        }
    };
    let report = poll.dispatch(action);
    state().lobby.route(0, report)
}
