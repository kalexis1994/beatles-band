//! Disposable profile only. Compare two single-note strikes, then stop.
use crate::{benchmark::report, drum_surface::DrumSurface};
use std::{cell::RefCell, sync::LazyLock};

pub(super) fn matches_surface(tom: bool) -> bool {
    static TOMS_ONLY: LazyLock<bool> =
        LazyLock::new(|| std::env::var("BAND_DRUM_TOMS_ONLY").as_deref() == Ok("1"));
    !super::beatlemania_trial::enabled() && (tom || !*TOMS_ONLY)
}

#[derive(Default)]
struct Probe {
    manager: u32,
    index: Option<u32>,
    count: usize,
    next: Option<DrumSurface>,
}
thread_local! {static PROBE:RefCell<Probe>=RefCell::new(Probe::default());}

pub(super) fn offer(manager: u32, index: u32, expected: DrumSurface) {
    PROBE.with_borrow_mut(|p| {
        if p.manager != manager {
            *p = Probe {
                manager,
                ..Default::default()
            };
        }
        if p.index.is_some() || p.count >= 2 {
            return;
        }
        let Some(opposite) = DrumSurface::PAIRED
            .into_iter()
            .find(|pair| pair.contains(&expected))
            .and_then(|pair| pair.into_iter().find(|s| *s != expected))
        else {
            return;
        };
        p.next = Some(if p.count == 0 { opposite } else { expected });
        p.index = Some(index);
    });
}

pub(crate) fn press(
    session: &mut super::Session,
    kit: Option<&mut crate::rock_band_drums::Kit>,
) -> u16 {
    let targets = session.targets[0];
    if super::beatlemania_trial::enabled() {
        return session.beatlemania.press(targets, kit);
    }
    PROBE.with_borrow_mut(|p| {
        let Some(hit) = p.next.take() else { return 0 };
        let buttons = if let Some(kit) = kit {
            kit.play([hit].into_iter(), targets)
        } else {
            crate::midi_input::trial_kit::Kit::default().poll(
                [hit],
                targets,
                std::time::Instant::now(),
            )
        };
        report(format!(
            "drum-probe attempt={} surface={hit:?} forwarded={}",
            p.count + 1,
            buttons != 0
        ));
        buttons
    })
}

pub(super) fn observe(manager: u32, index: u32, gem: &[u8; 64]) {
    PROBE.with_borrow_mut(|p| {
        if p.manager == manager && p.index == Some(index) && (gem[0x2c] != 0 || gem[0x2d] != 0) {
            p.count += 1;
            p.index = None;
            report(format!(
                "drum-result attempt={} hit={} miss={}",
                p.count, gem[0x2c], gem[0x2d]
            ));
        }
    });
}
