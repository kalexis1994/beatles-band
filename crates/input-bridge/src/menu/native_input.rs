use super::{dispatch::Guest, geometry::LabelTransform};
use crate::local_lobby::Observation;
use crate::state;
use input_prompts::controls::Device;

pub(crate) type GuestCall = extern "C-unwind" fn(u32, u32, u64, u64, u64, u64, &mut u64) -> bool;

#[cfg(any(windows, target_os = "linux"))]
#[path = "guest_copy.rs"]
mod guest_copy;

// SAFETY: registered for BLES00532 imports before the guest starts. The
// adapter only writes through bounded OS-checked copies into guest memory.
#[cfg(any(windows, target_os = "linux"))]
#[unsafe(no_mangle)]
pub extern "C" fn band_microphone_call(
    base: *mut u8,
    nid: u32,
    first: u64,
    output: u32,
    capacity: u32,
) -> i32 {
    let mut input = state();
    let crate::Input {
        microphones, audio, ..
    } = &mut *input;
    let result = microphones.call(audio, nid, first, capacity, |bytes| {
        guest_copy::microphone_output(base, output, bytes)
    });
    if crate::local_lobby::trace_enabled()
        && !matches!(
            nid,
            0x72165a7f | 0x1b42101b | 0x186cb1fb | 0x65bf9ea3 | 0xa52d2ae4
        )
    {
        eprintln!("[mic] {nid:08x} {first:x} {output:x} {capacity:x} -> {result}");
    }
    result
}

#[cfg(any(windows, target_os = "linux"))]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_owns_stage_trigger(base: *const u8, object: u32) -> bool {
    let read = |address, buffer: &mut [u8]| guest_copy::read(base, address, buffer);
    super::guest_ui::stage::owns_trigger(&super::guest_ui::Memory(&read), object)
}

#[cfg(any(windows, target_os = "linux"))]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_suppress_stage_animation(
    base: *const u8,
    object: u32,
    message: u32,
) -> bool {
    let read = |address, buffer: &mut [u8]| guest_copy::read(base, address, buffer);
    super::guest_ui::stage::suppress_stage_animation(
        &super::guest_ui::Memory(&read),
        object,
        message,
    )
}

#[cfg(any(windows, target_os = "linux"))]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C-unwind" fn band_prepare_stage_panel(base: *mut u8, directory: u32, call: GuestCall) {
    let read = |address, buffer: &mut [u8]| guest_copy::read(base, address, buffer);
    super::guest_ui::stage::prepare_draw(
        directory,
        &super::guest_ui::Memory(&read),
        &Poll::new(base, call),
        |edit| guest_copy::stage_property(base, edit),
    );
}

#[cfg(any(windows, target_os = "linux"))]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_control_header(base: *mut u8, directory: u32, restore: u64) -> u64 {
    use super::guest_ui::{Memory, control_settings, stage};
    let copy = |address, buffer: &mut [u8]| guest_copy::read(base, address, buffer);
    if let Some(token) =
        super::guest_ui::profile_dialog::captions(&Memory(&copy), directory, restore, |edit| {
            guest_copy::stage_property(base, edit)
        })
    {
        return token;
    }
    let panel = control_settings::active_panel();
    if restore == 0 && panel.is_none() {
        return 0;
    }
    stage::control_header(&Memory(&copy), directory, panel, restore, |edit| {
        guest_copy::stage_property(base, edit)
    })
    .unwrap_or(0)
}

#[cfg(any(windows, target_os = "linux"))]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_owns_instrument_label(base: *const u8, label: u32) -> bool {
    let read = |address, buffer: &mut [u8]| guest_copy::read(base, address, buffer);
    super::guest_ui::stage::owns_instrument_label(&super::guest_ui::Memory(&read), label)
}

// Borrowed only for the current pad callback. No VM pointers cross
// into the shared input state.
pub(crate) struct Poll {
    base: *mut u8,
    call: GuestCall,
}

impl Poll {
    pub(crate) fn new(base: *mut u8, call: GuestCall) -> Self {
        Self { base, call }
    }

    #[cfg(any(windows, target_os = "linux"))]
    pub(crate) fn snapshot(&self) -> super::Layout {
        let copy = |address, buffer: &mut [u8]| guest_copy::read(self.base, address, buffer);
        let count = |list_state: u32| self.call(0x003a_bdf0, [list_state.into(), 0, 0, 0]);
        use super::guest_ui::{Memory, stage};
        let memory = Memory(&copy);
        let (mut layout, observation, stage) = super::guest_ui::snapshot(&memory, &count);
        let stage = if matches!(observation, Observation::Transition) {
            let previous = state().stage;
            if let crate::performance::Stage::Selected(song) = previous {
                Some(super::guest_ui::performance::leaving_difficulty(
                    &memory, song,
                ))
            } else {
                None
            }
        } else {
            stage
        };
        let write = |edit| guest_copy::stage_property(self.base, edit);
        // Use the same membership snapshot for role indicators, input and
        // background animation. Release the lock before calling guest code.
        let (local, feedback, profiles, cue, meters, enabled, pickups) = {
            let mut input = state();
            if let Some(stage) = stage {
                #[cfg(all(feature = "song-benchmark", target_os = "linux"))]
                if let crate::performance::Stage::Selected(song) = stage
                    && stage != input.stage
                {
                    crate::benchmark::selected_song(song.name());
                }
                input.stage = stage;
            }
            input.update_drums(
                &memory,
                layout.as_ref().is_some_and(|layout| layout.playing()),
                &write,
            );
            let styles = input.lobby.profiles.guitars;
            let buttons = input.controller_buttons;
            let viewport = input.menu.settings_viewport;
            input.live_tracks.update(
                &memory,
                layout.as_ref().is_some_and(|layout| layout.playing()),
                styles,
                buttons,
                viewport,
                &write,
            );
            let notice = input.intro.awaiting_notice()
                && matches!(observation, Observation::Outside)
                && super::guest_ui::profile_dialog::autosave_notice(&memory);
            input.intro.observe(observation, notice);
            input.setup.observe(observation);
            input.lobby.observe(observation);
            let enabled = input
                .game_settings
                .enabled(crate::game_settings::GameOption::GuitarEffects);
            let pickups = input
                .routed_reports
                .map(|report| report.and_then(|packet| packet.pickup()));
            let crate::Input {
                microphones, lobby, ..
            } = &mut *input;
            microphones.refresh(lobby, observation);
            (
                lobby.local,
                lobby.local.then(|| lobby.take_role_feedback()),
                lobby.seat_profiles,
                lobby.take_selector_cue(),
                lobby.vocal_meters(microphones.device_ids()),
                enabled,
                pickups,
            )
        };
        if !matches!(observation, Observation::Transition)
            && let Some(stage) = stage
        {
            super::guest_ui::guitar_processor::update(
                self, &memory, stage, enabled, pickups, &write,
            );
        }
        #[cfg(all(windows, feature = "song-benchmark"))]
        super::guest_ui::guitar_effects::observe(
            self,
            &memory,
            layout.as_ref().is_some_and(|layout| layout.playing()),
            &write,
        );
        super::guest_ui::profile_dialog::update(
            &memory,
            self,
            layout.as_ref().map_or(0, |layout| layout.screen),
        );
        if let Some(cue) = cue {
            cue.play(self);
        }
        if local
            && matches!(observation, Observation::Lobby(_))
            && let Some(applied) =
                super::guest_ui::lobby::refresh_seat_offers(&memory, self, profiles)
            && profiles != Some(applied)
        {
            state().lobby.seat_profiles = Some(applied);
        }
        let (anchors, devices, desktop_seat) = match observation {
            Observation::Parts(seats, _) if local => {
                let input = state();
                (
                    input.lobby.difficulty_anchors(&seats),
                    input.lobby.style_devices(&seats),
                    input.lobby.desktop_difficulty_seat(&seats),
                )
            }
            _ => (None, [None; 4], None),
        };
        if !matches!(
            observation,
            Observation::Transition | Observation::Unavailable
        ) {
            let prompts = stage::difficulty::update(&memory, self, anchors, devices, write);
            state().lobby.style_prompts = prompts;
        }
        if let Some(seat) = desktop_seat {
            layout = super::guest_ui::difficulty_layout(&memory, seat);
        }
        let anchors = stage::update(&memory, self, feedback, meters, write);
        {
            let mut input = state();
            input.lobby.anchors = anchors;
            input.lobby.help_bar_center_y = layout.as_ref().and_then(|layout| {
                layout
                    .prompts
                    .iter()
                    .find(|target| target.action == Some(input_prompts::controls::Button::Circle))
                    .map(|target| target.bounds.center_y())
            });
        }
        if matches!(
            observation,
            Observation::MainMenu | Observation::LocalMenu | Observation::Lobby(_)
        ) {
            let previous = state().labels.source;
            if let Some(labels) = super::guest_ui::locale::refresh(&memory, previous) {
                state().labels = labels.into();
            }
        }
        let mut layout = layout.unwrap_or_default();
        super::guest_ui::song_manager::update(&memory, self, &mut layout);
        super::guest_ui::control_settings::update(&memory, self, &mut layout, write);
        let menu = matches!(observation, Observation::MainMenu | Observation::LocalMenu);
        super::updates::publish(&mut layout, menu);
        #[cfg(target_os = "linux")]
        crate::render_pacing::vulkan::publish_gameplay(layout.playing());
        layout
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    pub(crate) fn snapshot(&self) -> super::Layout {
        state().lobby.observe(Observation::Unavailable);
        Default::default()
    }

    pub(crate) fn dispatch(&self, action: super::Action) -> u16 {
        #[cfg(any(windows, target_os = "linux"))]
        if super::updates::pointer(&action, self)
            || super::guest_ui::song_manager::pointer(&action, self)
            || super::guest_ui::control_settings::pointer(&action)
        {
            return 0;
        }
        action.dispatch(self)
    }

    pub(crate) fn settings_input(&self, port: usize, buttons: u16) -> bool {
        #[cfg(any(windows, target_os = "linux"))]
        {
            if port == 0 && state().setup.controller(port, buttons) {
                return true;
            }
            super::updates::route(port, buttons, self)
                || super::guest_ui::song_manager::route(port, buttons, self)
                || super::guest_ui::control_settings::route(port, buttons, self)
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            let _ = (port, buttons);
            false
        }
    }
}

#[cfg(any(windows, target_os = "linux"))]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C-unwind" fn band_draw_control_settings(
    base: *mut u8,
    button: u32,
    call: GuestCall,
) -> bool {
    let guest = Poll::new(base, call);
    let read = |address, bytes: &mut [u8]| guest_copy::read(base, address, bytes);
    super::guest_ui::song_manager::prepare_button(&super::guest_ui::Memory(&read), &guest, button);
    super::guest_ui::profile_dialog::draw(button, &guest)
        || super::guest_ui::control_settings::draw(button, &guest)
}

impl Guest for Poll {
    fn call(&self, entry: u32, [a, b, c, d]: [u64; 4]) -> Option<u32> {
        if self.base.is_null() {
            return None;
        }
        let mut result = 0;
        (self.call)(entry, 0x00ba_5f00, a, b, c, d, &mut result).then_some(result as u32)
    }
    #[cfg(any(windows, target_os = "linux"))]
    fn word(&self, address: u32) -> Option<u32> {
        let mut bytes = [0; 4];
        guest_copy::read(self.base, address, &mut bytes).then(|| u32::from_be_bytes(bytes))
    }
    #[cfg(any(windows, target_os = "linux"))]
    fn initialize(&self, address: u32, bytes: &[u8]) -> bool {
        guest_copy::initialize(self.base, address, bytes)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    fn word(&self, _: u32) -> Option<u32> {
        None
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    fn initialize(&self, _: u32, _: &[u8]) -> bool {
        false
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn band_pointer_event(x: f32, y: f32, event: u32) {
    let mut input = state();
    if input.setup.pointer(x, y, event) {
        if event <= 2 && input.setup.pointer_on_control() {
            input.last_controller = None;
            input.controls.active = Device::Mouse;
        }
        return;
    }
    if input.captured_click || input.capturing() {
        return;
    }
    if input.updates.toast_pointer([x, y], event) {
        input.menu.cancel();
        input.last_controller = None;
        input.controls.active = Device::Mouse;
        return;
    }
    if input.lobby.pointer(x, y, event) {
        if input.lobby.player(0).is_some() {
            input.last_controller = None;
            input.controls.active = Device::Mouse;
        }
        input.menu.cancel();
        return;
    }
    use super::PointerEvent;
    let event = match event {
        0 => PointerEvent::Move,
        1 => PointerEvent::Press,
        2 => PointerEvent::Release,
        3 => PointerEvent::Leave,
        _ => {
            input.binding_scroll = Default::default();
            return input.menu.cancel();
        }
    };
    if input.bar_event([x, y], &event) || input.menu.pointer_event([x, y], event) {
        input.last_controller = None;
        input.controls.active = Device::Mouse;
    }
}

/// # Safety
/// The sink lends an exclusive transform copy and contiguous guest spans
/// covering the indexed label and the first 64 KiB of its font until return.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_menu_label(
    transform: *mut LabelTransform,
    vertices: *const u8,
    len: usize,
    font: *const u8,
    font_len: usize,
) -> u32 {
    if transform.is_null()
        || vertices.is_null()
        || font.is_null()
        || font_len != 65536
        || !(4 * 36..=512 * 4 * 80).contains(&len)
    {
        return 0;
    }
    // SAFETY: the adapter owns this stack copy exclusively until return.
    let transform = unsafe { &mut *transform };
    if !transform.may_be_label() {
        return 0;
    }
    {
        let mut input = state();
        if input.menu.shown.kind == super::layout::ScreenKind::ControlSettings
            || input.menu.shown.list.is_some()
            || input.lobby.anchors.is_some()
        {
            let [sx, sy, _, _] = transform.viewport;
            input.menu.settings_viewport = Some([sx.abs(), sy.abs()]);
        }
        if input.menu.position.is_none() {
            return 0;
        }
    }
    // SAFETY: the caller checked both mappings and keeps the draw alive.
    let (vertices, font) = unsafe {
        (
            std::slice::from_raw_parts(vertices, len),
            std::slice::from_raw_parts(font, font_len),
        )
    };
    let signature = font.iter().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    });
    transform
        .label(vertices, signature)
        .map_or(0, |label| state().menu.draw(label, transform) as u32)
}
