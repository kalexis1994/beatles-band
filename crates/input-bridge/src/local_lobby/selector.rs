//! The screen owns player choices. The render thread gets a small immutable
//! view, never a pointer into a guest panel or a lock held across rendering.
use super::{LocalLobby, PORT_COUNT, device};
use band_lobby::{Direction, PerformanceRole};
mod artwork;
pub(crate) use artwork::text as panel_text;
mod footer;
pub(super) use footer::MenuHints;
pub(crate) use surface::fade;
mod markers;
mod style_prompts;
mod vocals;
pub(crate) use style_prompts::{StylePrompt, StylePrompts};
#[allow(unsafe_code)]
mod surface;

pub(crate) const WIDTH: u32 = 1664;
pub(crate) const HEIGHT: u32 = 1024;
pub(crate) const LEFT: u32 = (1920 - WIDTH) / 2;
pub(crate) const TOP: u32 = 32;
const ROLES: [PerformanceRole; 4] = PerformanceRole::ALL;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Token {
    icon: input_prompts::device_icons::DeviceIcon,
    role: PerformanceRole,
    status: Status,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Selecting,
    Ready,
    Joining,
    Occupied,
    Unavailable,
    Disconnected,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct View {
    footer_center: u16,
    vocals: vocals::Panel,
    anchors: [[usize; 2]; 4],
    tokens: [Option<Token>; PORT_COUNT],
    hints: [Option<MenuHints>; PORT_COUNT],
    profiles: [Option<input_prompts::controls::Device>; PORT_COUNT],
    hover: Option<Target>,
    leader: Option<usize>,
    can_start: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Microphone(super::microphones::Command),
    Role(PerformanceRole),
    Move(Direction),
    Confirm,
    Start,
}
impl View {
    fn hit(self, x: f32, y: f32) -> Option<Target> {
        let x = x * 1920. - LEFT as f32;
        let y = y * 1080. - TOP as f32;
        for prompt in self.footer() {
            if prompt.contains(x, y) {
                return prompt.action;
            }
        }
        for (index, [cx, cy]) in self.anchors.into_iter().enumerate() {
            let role = ROLES[index];
            let dx = x - cx as f32;
            let dy = y - cy as f32;
            if role == PerformanceRole::Vocals
                && let Some(action) = self.vocals.hit([cx, cy], x, y)
            {
                return Some(Target::Microphone(action));
            }
            for marker in self.markers(index) {
                if (y - marker.y as f32).abs() <= 24. && dx.abs() < 163. {
                    if marker.port != 0 {
                        return None;
                    }
                    if dx.abs() < markers::HALF_WIDTH as f32 {
                        return Some(Target::Role(role));
                    }
                    let direction = if dx < 0. {
                        Direction::Left
                    } else {
                        Direction::Right
                    };
                    return marker
                        .can_move(direction)
                        .then_some(Target::Move(direction));
                }
            }
            if dx * dx + dy * dy <= 100. * 100. || (dx.abs() < 145. && (98.0..167.).contains(&dy)) {
                return Some(Target::Role(role));
            }
        }
        None
    }
}

impl LocalLobby {
    pub(crate) fn vocal_meters(
        &self,
        devices: [Option<microphone_input::EndpointId>; 3],
    ) -> [Option<[f32; 2]>; 3] {
        let Some(view) = self.view() else {
            return [None; 3];
        };
        let Some(column) = ROLES
            .iter()
            .position(|role| *role == PerformanceRole::Vocals)
        else {
            return [None; 3];
        };
        let anchor = view.anchors[column];
        devices.map(|device| view.vocals.meter(anchor, device?))
    }

    pub(crate) fn pointer(&mut self, x: f32, y: f32, event: u32) -> bool {
        let Some(view) = self.view() else {
            return false;
        };
        let target = (event <= 2).then(|| view.hit(x, y)).flatten();
        if self.player(0).is_none() && !matches!(target, Some(Target::Microphone(_))) {
            self.controls.hover = None;
            if event != 0 && event != 3 {
                self.controls.pressed = None;
            }
            // Swallow clicks over the hidden native panel without claiming
            // the desktop or switching a gamepad player's prompt source.
            return target.is_some();
        }
        if matches!(event, 1 | 2) && super::trace_enabled() {
            eprintln!(
                "[selector] pointer event={event} target={target:?} pressed={:?}",
                self.controls.pressed
            );
        }
        if event == 0 && target.is_some() && target != self.controls.hover {
            self.controls.cue = Some(crate::menu::Cue::Focus);
        }
        self.controls.hover = target;
        match event {
            1 => self.controls.pressed = target,
            2 if self.controls.pressed.take() == target => self.controls.click = target,
            // Leaving the client area does not release mouse capture. Only
            // button-up over the original target can complete the click.
            0..=3 => {}
            _ => self.controls.pressed = None,
        }
        target.is_some()
    }

    fn view(&self) -> Option<View> {
        if self.transitioning {
            return None;
        }
        let seats = self.active()?;
        let mut leader = None;
        let tokens = std::array::from_fn(|port| {
            let connected = self.model.devices().controller(device(port)).is_some();
            let player = self.player(port)?;
            if self.model.leader() == Some(player.id) {
                leader = Some(port);
            }
            let status = if !connected {
                Status::Disconnected
            } else if player.ready {
                if self.is_admitted(port, player.role, &seats) {
                    Status::Ready
                } else {
                    Status::Joining
                }
            } else if self.model.reservations(player.role).next().is_some() {
                Status::Occupied
            } else if player.role == PerformanceRole::Vocals {
                if self.microphones.primary().is_some() || self.microphones.add().is_some() {
                    Status::Selecting
                } else {
                    Status::Unavailable
                }
            } else if self.model.can_confirm(player.id).is_err() {
                Status::Unavailable
            } else {
                Status::Selecting
            };
            Some(Token {
                icon: if self.midi_sources[port].is_some() {
                    input_prompts::device_icons::DeviceIcon::Midi
                } else {
                    self.profiles.icon(port)
                },
                role: player.role,
                status,
            })
        });
        let anchors = self.anchors?.map(|[x, y]| {
            [
                (x * 1920. - LEFT as f32).round() as usize,
                (y * 1080. - TOP as f32).round() as usize,
            ]
        });
        if anchors
            .iter()
            .any(|[x, y]| *x < 162 || *x > WIDTH as usize - 162 || *y > HEIGHT as usize - 360)
        {
            return None;
        }
        // Focus follows an unconfirmed player into Vocals. This is a view
        // preference only: horizontal navigation still leaves the column.
        let mut focus = self.controls.mic_focus;
        for (port, token) in tokens.iter().enumerate() {
            if focus[port].is_none()
                && token.is_some_and(|t| {
                    t.role == PerformanceRole::Vocals
                        && !matches!(
                            t.status,
                            Status::Joining | Status::Ready | Status::Disconnected
                        )
                })
            {
                focus[port] = Some(self.microphones.primary().map_or_else(
                    || self.microphones.first(),
                    super::microphones::Focus::Device,
                ));
            }
        }
        Some(View {
            footer_center: footer::center(self.help_bar_center_y),
            vocals: vocals::Panel::new(&self.microphones, focus),
            anchors,
            hints: std::array::from_fn(|port| {
                self.midi_menus[port]
                    .as_ref()
                    .map(|menu| menu.hints)
                    .or_else(|| {
                        let physical = self.physical_menu(port)?;
                        Some(MenuHints::new(port, |button| physical.hint(button)))
                    })
            }),
            profiles: std::array::from_fn(|port| {
                (self.midi_sources[port].is_none()
                    && self.physical_menu(port).is_none()
                    && (port == 0 || self.connected(port)))
                .then(|| self.profiles.prompts(port))
            }),
            tokens,
            hover: self.controls.hover,
            leader,
            can_start: leader.is_some_and(|port| self.can_start(port, &seats)),
        })
    }
}
