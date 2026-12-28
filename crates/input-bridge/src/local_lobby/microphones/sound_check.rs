//! Exclusive temporary capture for Audio Devices. No guest registration,
//! disk recording or speaker feedback is involved.
use super::{Discovery, EndpointId, Preview, trace_enabled};
use crate::audio::{InputMeter, Reading, Settings};

pub(super) struct Session {
    pub id: EndpointId,
    meter: InputMeter,
}

impl Discovery {
    pub fn testing(&self) -> Option<EndpointId> {
        self.sound_check.as_ref().map(|test| test.id)
    }

    pub fn stop_test(&mut self) {
        if self.sound_check.take().is_none() {
            return;
        }
        if let Some(service) = &self.service
            && let Err(e) = service.preview(self.preview.clone())
        {
            eprintln!("[audio] Cannot end microphone test: {e}");
        }
        if trace_enabled() {
            eprintln!("[audio] Microphone test stopped");
        }
    }

    pub fn toggle_test(&mut self, id: EndpointId) {
        if self.sound_check.is_some() {
            self.stop_test();
            return;
        }
        if self.preview != Preview::Off {
            return;
        }
        let Some(service) = &self.service else {
            return;
        };
        if let Err(e) = service.preview(Preview::Selected(vec![id])) {
            eprintln!("[audio] Cannot start microphone test: {e}");
            return;
        }
        self.sound_check = Some(Session {
            id,
            meter: InputMeter::default(),
        });
        if trace_enabled() {
            eprintln!("[audio] Microphone test started");
        }
    }

    pub fn test_reading(&mut self, id: Option<EndpointId>, settings: &Settings) -> Option<Reading> {
        // Automatic selection can change on hotplug. Never start capturing
        // a different physical device without another explicit request.
        if self.testing() != id {
            self.stop_test();
            return None;
        }
        let test = self.sound_check.as_mut()?;
        let source = self
            .inventory
            .inputs
            .iter()
            .find(|i| i.endpoint.id == test.id && i.error.is_none())?;
        if source.level(0).is_none() {
            test.meter = InputMeter::default();
            return None;
        }
        let mut bytes = [0u8; 9600];
        let size = source.read_pcm(&mut bytes);
        settings.apply_volume(test.id, &mut bytes[..size]);
        test.meter.push(&bytes[..size]);
        Some(test.meter.reading())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_test_is_not_a_singer_and_cannot_follow_hotplug() {
        let mut discovery = Discovery {
            sound_check: Some(Session {
                id: EndpointId(3),
                meter: Default::default(),
            }),
            ..Default::default()
        };
        assert_eq!(discovery.preview, Preview::Off);
        let settings = Settings::default();
        assert_eq!(
            discovery.call(&settings, 0x65bf9ea3, 1, 0, |_| unreachable!()),
            0
        );
        assert_eq!(discovery.test_reading(Some(EndpointId(5)), &settings), None);
        assert_eq!(discovery.testing(), None);
        assert_eq!(discovery.preview, Preview::Off);
    }
}
