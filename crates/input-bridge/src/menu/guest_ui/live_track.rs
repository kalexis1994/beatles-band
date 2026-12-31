//! The chart keeps its authored slots for timing, scoring and chords.
//! A Live player gets a separate three-lane projection of the active gems.
mod art;
mod binding;
mod bridge;
mod hits;
mod neck;
#[cfg(test)]
mod tests;
use super::{
    Memory, lobby,
    projection::{Camera, scalar},
    stage::Property,
    word,
};
use crate::{instrument::GuitarAction, local_lobby::PORT_COUNT};
pub(crate) use art::draw;
use binding::{Binding, Owner, Part};
use input_prompts::guitar::Style;
use instrument_layout::{Mode, Position};
const LAYOUT: instrument_layout::Layout<5> = Mode::GuitarLive.five_fret();
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct Session {
    bindings: [Option<Binding>; PORT_COUNT],
    reported: [Option<bool>; PORT_COUNT],
    pub(crate) tracks: Arc<Vec<Track>>,
}

type Point = [f32; 2];
#[derive(Clone)]
pub(crate) struct Track {
    part: Part,
    rails: [[Mark; 2]; 2],
    extension: neck::Extension,
    lines: [[Point; 2]; 3],
    targets: [Mark; 3],
    plate: bridge::Plate,
    notes: Vec<Note>,
    hit_progress: [Option<f32>; 3],
    blocks: [Option<bridge::Block>; 3],
}

#[derive(Clone, Copy)]
struct Mark {
    point: Point,
    width: f32,
}

#[derive(Clone, Copy, Default)]
struct Ornament {
    hopo: bool,
    star: bool,
}

#[derive(Clone, Copy)]
struct Note {
    head: Mark,
    tail: Option<Mark>,
    position: Position,
    ornament: Ornament,
}

impl Session {
    pub(in crate::menu) fn update(
        &mut self,
        memory: &Memory<'_>,
        playing: bool,
        styles: [Option<Style>; PORT_COUNT],
        buttons: [u16; PORT_COUNT],
        viewport: Option<Point>,
        write: &impl Fn(Property) -> bool,
    ) {
        if self.bindings.iter().all(Option::is_none)
            && (!playing || !styles.contains(&Some(Style::Live)))
        {
            return;
        }
        let tracks = Arc::make_mut(&mut self.tracks);
        tracks.clear();
        let users = lobby::string_tracks(memory).unwrap_or_default();
        for (port, slot) in self.bindings.iter_mut().enumerate() {
            let live = playing && styles[port].map(Style::mode) == Some(Mode::GuitarLive);
            if !live && slot.is_none() {
                continue;
            }
            let Some((owner, dir)) =
                users[port].and_then(|(user, track)| Owner::read(memory, user, track))
            else {
                if !live {
                    *slot = None;
                    self.reported[port] = None;
                }
                continue;
            };
            if slot.as_ref().is_some_and(|b| b.owner != owner) {
                *slot = None;
            }
            if !live {
                if let Some(binding) = slot.take() {
                    binding.apply(memory, false, write);
                }
                self.reported[port] = None;
                continue;
            }
            if slot.is_none() {
                *slot = Binding::read(memory, owner, &dir);
            }
            let result = slot.as_mut().and_then(|binding| {
                let track = binding.frame(memory, &dir, buttons[port], viewport)?;
                binding.apply(memory, true, write)?;
                Some(track)
            });
            if let Some(track) = result {
                if self.reported[port] != Some(true) {
                    eprintln!(
                        "[live-track] Three lanes bound on port {port} for {:?}",
                        owner.part
                    );
                }
                self.reported[port] = Some(true);
                if dir[0x94] == 1 {
                    tracks.push(track);
                }
            } else {
                if let Some(binding) = slot.take() {
                    binding.apply(memory, false, write);
                }
                if self.reported[port] != Some(false) {
                    eprintln!(
                        "[live-track] Incomplete track on port {port}, keeping native layout"
                    );
                }
                self.reported[port] = Some(false);
            }
        }
    }
}

impl Binding {
    fn frame(
        &mut self,
        memory: &Memory<'_>,
        dir: &[u8],
        buttons: u16,
        viewport: Option<Point>,
    ) -> Option<Track> {
        let camera = Camera::read(memory, self.owner.camera)?.with_viewport(viewport);
        let origin = scalar(&memory.read::<4>(self.owner.origin.checked_add(0xe4)?)?, 0)?;
        let speed = scalar(dir, 0x270)?;
        let far = origin + scalar(dir, 0x274)?;
        let project = |x, y, z| {
            let point = camera.project([x, y, z])?;
            let width = (camera.project([x + self.width, y, z])?[0] - point[0]).abs();
            (width > 0. && width < 1.).then_some(Mark { point, width })
        };
        let unit = self.width.abs();
        let lane_mark = |lane: usize, side: f32, y: f32, height: f32| {
            let deck = bridge::deck_height(lane as f32 - 1.);
            project(
                self.lane(lane) + side * self.width,
                y,
                (deck + height) * unit,
            )
        };
        let target = |lane| lane_mark(lane, 0., origin, 0.);
        let end_offset = scalar(dir, 0x278)?;
        // Both halves share the exact same vertex at the raised bridge.
        // Below it, the strings descend to the original neck surface.
        let neck_mark = |across, depth: f32| {
            let height = if depth < 0. {
                0.
            } else {
                bridge::deck_height(across) * unit
            };
            project(self.center + across * self.width, origin + depth, height)
        };
        let extension = neck::Extension::project(self.meter(memory)?, unit, end_offset, neck_mark)?;
        // Missed notes must leave the strike line before the streak meter.
        let near = origin + end_offset.max(-unit * 0.45);
        let rail = |side: f32| {
            let across = side * LAYOUT.lanes() as f32 / 2.;
            Some([neck_mark(across, 0.)?, neck_mark(across, far - origin)?])
        };
        let plate = bridge::Plate::project(|across, depth, height| {
            camera.project([
                self.center + across * self.width,
                origin + depth * unit,
                height * unit,
            ])
        })?;
        let targets = [target(0)?, target(1)?, target(2)?];
        let line = |lane: usize| Some([targets[lane].point, lane_mark(lane, 0., far, 0.)?.point]);
        let mut notes = Vec::new();
        let mut hits = self.hits;
        active_gems(
            memory,
            self.owner.manager,
            &mut hits,
            origin / speed,
            |time, end, mask, drawable| {
                // Only project heads inside the visible neck. Missed notes can
                // remain in GemManager until their trailing widget expires.
                if time * speed < near {
                    return Some(());
                }
                let ornament = self.ornament(drawable);
                for (index, position) in LAYOUT.positions().iter().enumerate() {
                    if mask & (1 << index) != 0 {
                        let lift = bridge::height(*position, mask);
                        let gem_mark = |y| lane_mark(position.lane, 0., y, lift);
                        let head = gem_mark(time * speed)?;
                        let tail = if end > time {
                            Some(gem_mark((end * speed).min(far))?)
                        } else {
                            None
                        };
                        notes.push(Note {
                            head,
                            tail,
                            position: *position,
                            ornament,
                        });
                    }
                }
                Some(())
            },
        )?;
        use GuitarAction::*;
        let pressed =
            [Green, Red, Yellow, Blue, Orange].map(|action| buttons & action.button() as u16 != 0);
        let blocks = bridge::project_blocks(pressed, |lane, side, depth, height| {
            lane_mark(lane, side, origin + depth * unit, height)
        })?;
        let track = Track {
            extension,
            hit_progress: hits.progress(),
            part: self.owner.part,
            rails: [rail(-1.)?, rail(1.)?],
            lines: [line(0)?, line(1)?, line(2)?],
            targets,
            plate,
            notes,
            blocks,
        };
        self.hits = hits;
        Some(track)
    }
}

/// GemManager owns a half-open active range over 64-byte Gem records.
/// The mask is a big-endian halfword, independent of the mesh transform.
fn active_gems(
    memory: &Memory<'_>,
    manager: u32,
    hits: &mut hits::History,
    song_seconds: f32,
    mut emit: impl FnMut(f32, f32, u16, u32) -> Option<()>,
) -> Option<()> {
    let header = memory.read::<0x38>(manager)?;
    let begin = word(&header, 8)?;
    let end = word(&header, 12)?;
    let bytes = end.checked_sub(begin)?;
    let first = word(&header, 0x30)?;
    let last = word(&header, 0x34)?;
    if !bytes.is_multiple_of(64)
        || end > word(&header, 16)?
        || last > bytes / 64
        || last.checked_sub(first)? > hits::WINDOW_SIZE
    {
        return None;
    }
    let read_record = |index: u32| {
        let gem = memory.read::<64>(begin.checked_add(index.checked_mul(64)?)?)?;
        (word(&gem, 0)? == manager).then_some(gem)
    };
    let previous = hits.advance(begin, first, song_seconds);
    // A short note can leave the active window on the same tick as its hit.
    for index in previous.retired(first.min(bytes / 64)) {
        if let Some(gem) = read_record(index) {
            hits.observe(&previous, index, &gem);
        }
    }
    for index in first..last {
        let gem = read_record(index)?;
        let mask = hits.observe(&previous, index, &gem);
        if word(&gem, 0x18)? == 0 {
            continue;
        }
        if !(1..=31).contains(&mask) {
            return None;
        }
        let reference = word(&gem, 0x10)?;
        let drawable = u32::from_be_bytes(memory.read(reference.checked_add(0x10)?)?);
        emit(scalar(&gem, 0x20)?, scalar(&gem, 0x24)?, mask, drawable)?;
    }
    Some(())
}
