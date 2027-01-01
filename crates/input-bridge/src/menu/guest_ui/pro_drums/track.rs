use super::{Camera, DrumSurface, Head, Memory, Targets, markers::Markers, scalar, word};

pub(super) struct Projection {
    pub targets: Targets,
    #[cfg(all(windows, feature = "song-benchmark"))]
    pub window: super::beatlemania_trial::Window,
}

/// Validate the BandUser, GemTrack, directory and note vector together.
/// Slot zero is kick, one is red, and two through four share tom and cymbal.
pub(super) fn project(
    memory: &Memory<'_>,
    user: u32,
    track: u32,
    viewport: Option<[f32; 2]>,
    chart: &Markers,
    paired: [bool; 3],
    visible: &mut Vec<Head>,
) -> Option<Projection> {
    let header = memory.read::<0x80>(track)?;
    if word(&header, 0)? != 0xb0f710
        || word(&header, 12)? != track
        || word(&header, 0x28)? != user.checked_add(4)?
        || word(&header, 0x30)? != 0
        || word(&header, 0x34)? != 5
    {
        return None;
    }
    let dir = word(&header, 0x70)?;
    let manager = word(&header, 0x7c)?;
    let directory = memory.read::<0x31c>(dir)?;
    let list = memory.read::<0x38>(manager)?;
    let slots = word(&directory, 0x27c)?;
    let origin = word(&directory, 0x258)?;
    if word(&directory, 0)? != 0xad7230
        || word(&directory, 0x314)? != track
        || word(&directory, 0x318)? != track
        || word(&list, 0)? != dir
        || word(&list, 4)? != track.checked_add(0x28)?
        || word(&directory, 0x280)? != slots.checked_add(40)?
        || word(&directory, 0x284)? < slots.checked_add(40)?
        || word(&directory, 0x25c)? != origin.checked_add(0x170)?
    {
        return None;
    }
    let group = memory.read::<0x190>(origin)?;
    if word(&group, 0)? != 0xafc868 || word(&group, 0x18c)? != dir {
        return None;
    }
    let lane_positions = memory.read::<40>(slots)?;
    let camera = Camera::read(memory, word(&directory, 0x200)?)?.with_viewport(viewport);
    let speed = scalar(&directory, 0x270)?;
    if speed <= 0.0 {
        return None;
    }
    let now = scalar(&group, 0xe4)? / speed;
    let far = scalar(&directory, 0x274)?;
    let near = scalar(&directory, 0x278)?;
    if far <= 0. || near > 0. {
        return None;
    }
    let begin = word(&list, 8)?;
    let end = word(&list, 12)?;
    let size = end.checked_sub(begin)?;
    let first = word(&list, 0x30)?;
    let last = word(&list, 0x34)?;
    if begin == 0
        || !size.is_multiple_of(64)
        || end > word(&list, 16)?
        || last > size / 64
        || last.checked_sub(first)? > 128
    {
        return None;
    }
    let mut nearest = [0.25f32; 3];
    let mut targets = Targets::default();
    #[cfg(all(windows, feature = "song-benchmark"))]
    let mut window = super::beatlemania_trial::Window::new(manager, now).with_pairs(paired);
    #[cfg(all(windows, feature = "song-benchmark"))]
    let include_kick = super::beatlemania_trial::enabled();
    #[cfg(not(all(windows, feature = "song-benchmark")))]
    let include_kick = false;
    for index in first..last {
        let gem = memory.read::<64>(begin.checked_add(index.checked_mul(64)?)?)?;
        if word(&gem, 0)? != manager {
            return None;
        }
        #[cfg(all(windows, feature = "song-benchmark"))]
        if include_kick {
            window.observe_judgment(index, gem[0x2c], gem[0x2d]);
        } else if super::trial() {
            super::trial::observe(manager, index, &gem);
        }
        if gem[0x2c] != 0 || gem[0x2d] > 1 || word(&gem, 0x18)? == 0 {
            continue;
        }
        let mask = u16::from_be_bytes([gem[0x30], gem[0x31]]);
        if mask == 0 || (!include_kick && mask & 0x1e == 0) {
            continue;
        }
        let game_gem = memory.read::<16>(word(&gem, 4)?)?;
        let tick = word(&game_gem, 4)?;
        let time = scalar(&gem, 0x20)?;
        if (time * 1000. - scalar(&game_gem, 0)?).abs() > 1.0 || mask > 31 {
            return None;
        }
        let delta = time - now;
        let missed = gem[0x2d] == 1;
        #[cfg(all(windows, feature = "song-benchmark"))]
        if !missed && include_kick {
            window.offer(index, delta, mask, chart, tick);
        }
        if mask & 0x1e == 0 {
            continue;
        }
        let references = super::widgets::linked(memory, dir, &gem)?;
        for (pad, widget) in references.into_iter().enumerate() {
            let slot = pad + 1;
            if mask & (1 << slot) == 0 {
                continue;
            }
            let mut cymbal = false;
            if let Some(lane) = pad.checked_sub(1).filter(|&lane| paired[lane]) {
                let tom = chart.tom(lane, tick);
                cymbal = !tom;
                let required = DrumSurface::PAIRED[lane][usize::from(!tom)];
                if !missed && delta.abs() < nearest[lane] {
                    nearest[lane] = delta.abs();
                    targets.0[lane] = Some(required);
                }
                #[cfg(all(windows, feature = "song-benchmark"))]
                if !missed
                    && super::trial()
                    && super::trial::matches_surface(tom)
                    && mask.count_ones() == 1
                    && (0.0..=0.045).contains(&delta)
                {
                    super::trial::offer(manager, index, required);
                }
            }
            let Some(widget) = widget else {
                if cymbal && !missed {
                    return None;
                }
                continue;
            };
            if directory[0x94] != 1 {
                continue;
            }
            let x = scalar(&lane_positions, slot * 8)?;
            let z = scalar(&lane_positions, slot * 8 + 4)?;
            let neighbor = if slot == 1 { 2 } else { slot - 1 };
            let unit = (x - scalar(&lane_positions, neighbor * 8)?).abs();
            let origin = [x, time * speed, z];
            let center = camera.project(origin)?;
            let edge = camera.project([x + unit, time * speed, z])?;
            let width = (center[0] - edge[0]).abs();
            if !(0.0001..1.0).contains(&width) {
                return None;
            }
            let distance = delta * speed;
            let opacity = fade(distance, near, far, unit);
            visible.push(Head {
                opacity,
                camera,
                origin,
                unit,
                pad,
                cymbal,
                widget,
            });
        }
    }
    Some(Projection {
        targets,
        #[cfg(all(windows, feature = "song-benchmark"))]
        window,
    })
}

// The active range includes prefetched notes beyond the playable surface.
// Keep ownership while they fade so their native rectangles never flash.
pub(super) fn fade(distance: f32, near: f32, far: f32, unit: f32) -> u8 {
    let entry = ((far - distance) / unit - 0.5) * 0.62;
    let exit = (distance - near.max(-0.65 * unit)) / (0.38 * unit);
    let t = entry.min(exit).clamp(0., 1.);
    (255. * t * t * (3. - 2. * t)).round() as u8
}
