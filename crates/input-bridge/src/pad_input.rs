//! PS3Recomp pad callbacks. Only a fresh desktop poll can consume queued
//! desktop gestures. Physical reports update the glyph source independently.
// SAFETY: export names match native/input_bridge.h. The guest pointer is
// borrowed by Poll only until the callback returns on the PPU thread.
use crate::{desktop, instrument, local_lobby, menu, state};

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
    let kind = match (port, class) {
        (0, _) => DeviceKind::KeyboardMouse,
        (_, 1) => DeviceKind::Guitar,
        (_, 2) => DeviceKind::Drums,
        _ => DeviceKind::Gamepad,
    };
    let mut input = state();
    if !connected {
        input.controller_buttons[port] = 0;
    }
    input.lobby.connection(port, connected.then_some(kind));
    let default = if port == 0 {
        *instrument::PLAYER_ONE
    } else {
        instrument::Instrument::Guitar
    };
    input.lobby.instrument(port, default).peripheral()
}

#[unsafe(no_mangle)]
pub extern "C-unwind" fn band_controller_buttons(
    port: u32,
    buttons: u16,
    base: *mut u8,
    call: menu::GuestCall,
) -> u16 {
    let mut input = state();
    let Some(previous) = input.controller_buttons.get_mut(port as usize) else {
        return buttons;
    };
    let pressed = buttons & !*previous;
    *previous = buttons;
    if pressed != 0 {
        input.controls.active = input_prompts::controls::Device::Xbox;
        input.menu.cancel();
    }
    if let Some((report, action)) = input.lobby.part_input(port as usize, buttons) {
        drop(input);
        menu::Poll::new(base, call).dispatch(action);
        return report;
    }
    input.lobby.route(port as usize, buttons)
}

#[unsafe(no_mangle)]
pub extern "C-unwind" fn band_pad_report(
    buttons: u16,
    guest_base: *mut u8,
    call: menu::GuestCall,
) -> u16 {
    let poll = menu::Poll::new(guest_base, call);
    let (layout, observation) = poll.snapshot();
    let action = {
        let mut input = state();
        input.lobby.observe(observation);
        let profile = input.lobby.instrument(0, *instrument::PLAYER_ONE);
        let context = if input.lobby.active().is_some() {
            desktop::Context::SelectingRole
        } else {
            desktop::Context::for_screen(profile, layout.playing())
        };
        input.set_context(context);
        input.menu.publish(layout);
        let (report, wheel) = input.controls.read_with_wheel(buttons);
        if let Some((report, action)) = input.lobby.part_input(0, report) {
            drop(input);
            poll.dispatch(action);
            return report;
        }
        if report == 0 {
            input.menu.read()
        } else {
            input.menu.cancel();
            let Some(action) = wheel.and_then(|delta| input.menu.scroll(delta)) else {
                return input.lobby.route(0, report);
            };
            action
        }
    };
    let report = poll.dispatch(action);
    state().lobby.route(0, report)
}
