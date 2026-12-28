//! Device discovery is independent of controller ownership. Never join a
//! singer or claim a gamepad just because a new microphone appeared.
use super::{LocalLobby, Observation, trace_enabled};
use band_lobby::{BandLobby, MicrophoneChannel};
use microphone_input::{EndpointId, Inventory, Preview, Service};
use std::sync::Arc;
mod guest;
mod selection;
mod sound_check;
pub(crate) use selection::{Command, Focus, LIMIT, Selection};

#[derive(Default)]
pub(crate) struct Discovery {
    devices: guest::Devices,
    service: Option<Service>,
    inventory: Arc<Inventory>,
    // Guest registrations only see this list. A settings test owns a
    // separate, exclusive capture and cannot join the vocal seat.
    preview: Preview,
    sound_check: Option<sound_check::Session>,
}

impl Discovery {
    pub(crate) fn device_ids(&self) -> [Option<EndpointId>; LIMIT] {
        self.devices.ids()
    }

    pub fn start() -> Self {
        match Service::start() {
            Ok(service) => Self {
                service: Some(service),
                ..Self::default()
            },
            Err(error) => {
                eprintln!("[microphones] Could not start discovery: {error}");
                Self::default()
            }
        }
    }

    pub fn refresh(&mut self, lobby: &mut LocalLobby, observation: Observation) {
        let Some(service) = &self.service else {
            return;
        };
        if let Some(latest) = service.latest()
            && !Arc::ptr_eq(&latest, &self.inventory)
        {
            if let Some(error) = &latest.error
                && self.inventory.error != latest.error
            {
                eprintln!("[microphones] {error}");
            }
            if trace_enabled() {
                eprintln!("[microphones] inputs={}", latest.inputs.len());
            }
            let endpoints = latest
                .inputs
                .iter()
                .filter(|input| input.error.is_none())
                .map(|input| (input.endpoint.id, input.endpoint.channels));
            synchronize(&mut lobby.model, endpoints);
            lobby.microphones.update(
                latest
                    .inputs
                    .iter()
                    .filter(|input| input.error.is_none())
                    .map(|input| input.endpoint.clone()),
            );
            for focus in lobby.controls.mic_focus.iter_mut().flatten() {
                if *focus == Focus::Add && lobby.microphones.add().is_none() {
                    *focus = lobby.microphones.first();
                }
            }
            self.inventory = latest;
        }
        lobby.microphones.registered.clear();
        lobby.microphones.registered.extend(self.devices.active());
        let selecting = lobby.local
            && (matches!(observation, Observation::Lobby(_)) || lobby.vocal_owner().is_some());
        let requested = assigned_preview(&lobby.model, &lobby.microphones, selecting);
        if self
            .sound_check
            .as_ref()
            .is_some_and(|test| !lobby.microphones.connected(test.id) || requested != Preview::Off)
        {
            self.stop_test();
        }
        if self.preview != requested {
            if trace_enabled() {
                eprintln!("[microphones] preview={requested:?}");
            }
            if let Some(service) = &self.service
                && let Err(error) = service.preview(requested.clone())
            {
                eprintln!("[microphones] {error}");
            }
            self.preview = requested;
        }
    }
}

fn assigned_preview(model: &BandLobby, selection: &Selection, selecting: bool) -> Preview {
    if !selecting {
        return Preview::Off;
    }
    let mut endpoints: Vec<_> = selection.slots.iter().map(|device| device.id).collect();
    for singer in model
        .participants()
        .iter()
        .filter(|singer| singer.ready && selection.slots.is_empty())
    {
        if let Some(channel) = singer.microphone {
            let id = EndpointId(channel.endpoint);
            if !endpoints.contains(&id) {
                endpoints.push(id);
            }
        }
    }
    if endpoints.is_empty() {
        Preview::Off
    } else {
        Preview::Selected(endpoints)
    }
}

fn synchronize(model: &mut BandLobby, inputs: impl Iterator<Item = (EndpointId, u16)>) {
    let channels: Vec<_> = inputs
        .flat_map(|(id, count)| {
            (0..count).map(move |channel| MicrophoneChannel {
                endpoint: id.0,
                channel,
            })
        })
        .collect();
    let removed: Vec<_> = model
        .devices()
        .microphones()
        .filter(|channel| !channels.contains(channel))
        .collect();
    for channel in removed {
        model.disconnect_microphone(channel);
    }
    for channel in channels {
        model.connect_microphone(channel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use band_lobby::{ControlDevice, DeviceId, DeviceKind, LobbyError, PerformanceRole};

    #[test]
    fn reconnect_does_not_join_or_steal_guitar_or_restore_vocal_readiness() -> Result<(), LobbyError>
    {
        let mut model = BandLobby::default();
        model.connect_controller(ControlDevice::new(
            DeviceId(0),
            DeviceKind::KeyboardMouse,
            [PerformanceRole::Guitar],
        ));
        let guitar = model.join(DeviceId(0))?;
        model.confirm(guitar)?;
        let stereo = [(EndpointId(8), 2)];
        synchronize(&mut model, stereo.into_iter());
        assert_eq!(model.participants().len(), 1);
        assert_eq!(
            assigned_preview(&model, &Selection::default(), true),
            Preview::Off
        );
        let first = model.join_singer(MicrophoneChannel {
            endpoint: 8,
            channel: 0,
        })?;
        let second = model.join_singer(MicrophoneChannel {
            endpoint: 8,
            channel: 1,
        })?;
        model.confirm(first)?;
        model.confirm(second)?;
        assert_eq!(
            assigned_preview(&model, &Selection::default(), true),
            Preview::Selected(vec![EndpointId(8)])
        );
        assert_eq!(
            assigned_preview(&model, &Selection::default(), false),
            Preview::Off
        );
        synchronize(&mut model, [(EndpointId(8), 1)].into_iter());
        synchronize(&mut model, stereo.into_iter());
        assert!(model.participant(guitar)?.ready);
        assert!(model.participant(first)?.ready);
        assert!(!model.participant(second)?.ready);
        Ok(())
    }
}
