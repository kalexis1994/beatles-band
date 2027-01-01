//! Local Quickplay keeps its native notes, track clock and score keeper.
//! Only lanes with independently playable pads and cymbals opt into matching.
mod art;
#[cfg(all(windows, feature = "song-benchmark"))]
mod beatlemania_trial;
mod catalog;
#[cfg(all(windows, feature = "song-benchmark"))]
mod drum_coverage;
#[cfg(all(windows, feature = "song-benchmark"))]
mod fill_timing;
mod markers;
mod raster;
#[cfg(test)]
mod tests;
mod track;
#[cfg(all(windows, feature = "song-benchmark"))]
pub(crate) mod trial;
mod widgets;
use super::{
    Memory, lobby,
    projection::{Camera, scalar},
    word,
};
use crate::{
    drum_surface::{DrumSurface, Targets},
    local_lobby::PORT_COUNT,
    performance::Stage,
};
pub(crate) use art::draw;
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct Session {
    #[cfg(all(windows, feature = "song-benchmark"))]
    beatlemania: beatlemania_trial::Trial,
    catalog: catalog::Catalog,
    pub(crate) targets: [Targets; PORT_COUNT],
    pub(crate) heads: Arc<Vec<Head>>,
    visibility: widgets::Visibility,
    reported: [Option<bool>; PORT_COUNT],
}

#[derive(Clone, Copy)]
pub(crate) struct Head {
    camera: Camera,
    origin: [f32; 3],
    unit: f32,
    pad: usize,
    cymbal: bool,
    opacity: u8,
    widget: widgets::Widget,
}

impl crate::Input {
    #[cfg(windows)]
    pub(crate) fn drum_buttons(&mut self) -> u16 {
        #[cfg(feature = "song-benchmark")]
        if trial() {
            return trial::press(&mut self.drums, self.virtual_drums.as_mut());
        }
        if self.context == crate::desktop::Context::PlayingDrums
            && let Some(kit) = &mut self.virtual_drums
        {
            return kit.poll(self.drums.targets[0]);
        }
        0
    }

    pub(in crate::menu) fn update_drums(
        &mut self,
        memory: &Memory<'_>,
        playing: bool,
        write: &impl Fn(super::stage::Property) -> bool,
    ) {
        let enabled: [_; PORT_COUNT] = std::array::from_fn(|port| {
            #[cfg(windows)]
            if port == 0
                && let Some(kit) = &self.virtual_drums
            {
                return kit.paired_lanes();
            }
            #[cfg(all(windows, feature = "song-benchmark"))]
            if port == 0 && trial() {
                return [true; 3];
            }
            if let Some(paired) = self.lobby.profiles.drums[port] {
                return paired;
            }
            self.lobby.midi_sources[port]
                .as_deref()
                .and_then(|key| self.midi_profiles.get(key))
                .map(|profile| profile.bindings.paired_drums())
                .unwrap_or_default()
        });
        let tracked: [_; PORT_COUNT] = std::array::from_fn(|port| {
            // Classic kits still need the validated track clock for the
            // automated player, without turning on cymbal visuals or gates.
            #[cfg(all(windows, feature = "song-benchmark"))]
            if port == 0 && beatlemania_trial::enabled() {
                return true;
            }
            enabled[port].contains(&true)
        });
        let session = &mut self.drums;
        #[cfg(all(windows, feature = "song-benchmark"))]
        session.beatlemania.begin_poll();
        session.targets = Default::default();
        let active = tracked.contains(&true);
        if !active && !session.visibility.active() && session.heads.is_empty() {
            return;
        }
        if active {
            session.catalog.poll();
        }
        let visible = Arc::make_mut(&mut session.heads);
        visible.clear();
        let Stage::Playing(song) = self.stage else {
            #[cfg(all(windows, feature = "song-benchmark"))]
            {
                session.beatlemania.finish();
            }
            session.reported = Default::default();
            session.visibility.sync(memory, visible, write);
            return;
        };
        let Some(chart) = session
            .catalog
            .get(song.name())
            .filter(|_| active && playing)
        else {
            session.visibility.sync(memory, visible, write);
            return;
        };
        let tracks = lobby::instrument_tracks(memory, |family, part| family == 0 && part == 0)
            .unwrap_or_default();
        for (port, track) in tracks.into_iter().enumerate() {
            let Some((user, track)) = track.filter(|_| tracked[port]) else {
                continue;
            };
            let start = visible.len();
            let result = track::project(
                memory,
                user,
                track,
                self.menu.settings_viewport,
                chart,
                enabled[port],
                visible,
            );
            if session.reported[port] != Some(result.is_some()) {
                eprintln!(
                    "[drums] song={} port={port} paired={:?} verified={}",
                    song.name(),
                    enabled[port],
                    result.is_some()
                );
                session.reported[port] = Some(result.is_some());
            }
            match result {
                Some(projection) => {
                    session.targets[port] = projection.targets;
                    #[cfg(all(windows, feature = "song-benchmark"))]
                    if port == 0 && beatlemania_trial::enabled() {
                        session.beatlemania.observe(
                            memory,
                            user,
                            projection.window,
                            &visible[start..],
                            chart,
                        );
                    }
                }
                None => visible.truncate(start),
            }
        }
        session.visibility.sync(memory, visible, write);
    }
}

#[cfg(all(windows, feature = "song-benchmark"))]
fn trial() -> bool {
    static ENABLED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::var("BAND_BENCHMARK").as_deref() == Ok("1")
            && std::env::var("BAND_DRUM_TRIAL").as_deref() == Ok("1")
            && std::env::var_os("BAND_USER_ROOT")
                .is_some_and(|root| std::path::Path::new(&root).join("drums.fixture").is_file())
    });
    *ENABLED
}
