//! Discovery includes raw joysticks that do not yet own a game port.
//! Only the selected SDL instance can feed a learning session.
pub(crate) use super::generic_guitar::learning::{COUNT, Feedback, Gesture, Progress, WHAMMY};
use super::{
    GAMEPADS, Gamepads,
    generic_guitar::Profiles,
    sdl::{self, joystick},
};
use std::io;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Device {
    pub id: u32,
    pub name: String,
    pub configured: bool,
}

pub(crate) fn devices() -> Vec<Device> {
    let Ok(pads) = GAMEPADS.lock() else {
        return Vec::new();
    };
    pads.as_ref()
        .map(|pads| joystick::candidates(&pads.guitar_profiles))
        .unwrap_or_default()
}

pub(crate) struct Session(u32);

impl Session {
    pub fn begin(id: u32) -> Option<Self> {
        let mut guard = GAMEPADS.lock().ok()?;
        let pads = guard.as_mut()?;
        if pads.monitor.is_some() {
            return None;
        }
        pads.monitor = Some(joystick::Monitor::open(id)?);
        Some(Self(id))
    }

    pub fn progress(&self) -> Option<Progress> {
        GAMEPADS.lock().ok()?.as_mut()?.learning_progress(self.0)
    }

    pub fn skip(&self, step: usize) {
        if let Ok(mut guard) = GAMEPADS.lock()
            && let Some(pads) = guard.as_mut()
            && let Some(monitor) = pads.monitor.as_mut().filter(|m| m.id == self.0)
        {
            monitor.learner.skip(step);
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Ok(mut guard) = GAMEPADS.lock()
            && let Some(pads) = guard.as_mut()
            && pads.monitor.as_ref().is_some_and(|m| m.id == self.0)
        {
            pads.monitor = None;
        }
    }
}

pub(crate) fn save(id: u32, progress: Option<Progress>) -> io::Result<()> {
    let mapping = progress
        .map(|p| {
            p.mapping()
                .ok_or_else(|| io::Error::other("Incomplete guitar setup"))
        })
        .transpose()?;
    let offline = || io::Error::other("Guitar disconnected");
    let guid = {
        let guard = GAMEPADS.lock().map_err(|_| offline())?;
        guard.as_ref().ok_or_else(offline)?;
        joystick::guid(id)
    };
    if guid == [0; 16] {
        return Err(offline());
    }
    // File I/O runs without either the pad registry or shared input lock.
    let profiles = Profiles::save(&Profiles::path(), guid, mapping)?;
    let mut guard = GAMEPADS.lock().map_err(|_| offline())?;
    let pads = guard.as_mut().ok_or_else(offline)?;
    pads.apply_guitar_profiles(guid, profiles);
    Ok(())
}

impl Gamepads {
    // The SDK only probes empty player ports about once a second. Before
    // binding, a raw joystick may have no port at all. Drive its SDL updates
    // from the editor as well, without consuming a player's input queue.
    pub(super) fn learning_progress(&mut self, id: u32) -> Option<Progress> {
        self.refresh();
        let monitor = self.monitor.as_ref().filter(|m| m.id == id)?;
        Some(monitor.learner.progress)
    }

    pub(super) fn learning_instance(&self) -> Option<u32> {
        let monitor = self.monitor.as_ref()?;
        (monitor.learner.progress.step < COUNT).then_some(monitor.id)
    }

    fn apply_guitar_profiles(&mut self, guid: [u8; 16], profiles: Profiles) {
        self.guitar_profiles = profiles;
        self.failed_receivers
            .retain(|&id| joystick::guid(id) != guid);
        for slot in &mut self.slots[self.virtual_count..] {
            if let Some(id) = slot.as_ref().map(|pad| pad.id)
                && joystick::guid(id) == guid
            {
                *slot = sdl::Controller::open(id, &self.guitar_profiles);
            }
        }
        self.scanned = None;
    }
}
