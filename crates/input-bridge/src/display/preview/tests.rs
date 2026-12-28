use super::*;
use crate::display::{Control, Resolution, SceneQuality};

fn apply(display: &mut Display, now: Instant) -> Settings {
    let candidate = Settings {
        resolution: Resolution::Hd,
        fullscreen: true,
        show_performance: true,
        scene_quality: SceneQuality::Classic,
        ..display.current
    };
    display.change(&mut candidate.clone(), Control::Apply, true);
    assert_eq!(display.pending, Some(candidate));
    assert!(display.acknowledge(true, now).is_none());
    candidate
}

#[test]
fn timeout_restores_the_whole_draft_without_menu_ticks_or_disk_writes() {
    let mut display = Display::default();
    let original = display.current;
    let now = Instant::now();
    let candidate = apply(&mut display, now);
    assert_eq!(display.remaining(now), Some(15));
    assert_eq!(
        display.remaining(now + Duration::from_millis(14999)),
        Some(1)
    );
    let end = now + Duration::from_secs(15);
    assert_eq!(display.remaining(end), None);
    assert!(display.advance(end).is_none());
    assert_eq!(display.pending, Some(original));
    assert_ne!(original, candidate);
    assert!(display.acknowledge(true, end).is_none());
    assert!(!display.preview_active() && !display.saved && !display.failed);
    assert_eq!(display.current, original);
}

#[test]
fn acceptance_is_deadline_checked_and_only_committed_after_persistence() {
    let now = Instant::now();
    for (delay, expected) in [(14999, true), (15000, false), (15100, false)] {
        let mut display = Display::default();
        let candidate = apply(&mut display, now);
        display.decide(Decision::Keep, now + Duration::from_millis(delay));
        let saved = display.advance(now + Duration::from_secs(16));
        assert_eq!(display.current, Settings::default());
        assert_eq!(saved, expected.then_some(candidate));
        if expected {
            display.finish_save(candidate, true);
            assert_eq!(display.current, candidate);
            assert!(display.saved && display.pending.is_none());
        } else {
            assert_eq!(display.pending, Some(display.current));
        }
    }
}

#[test]
fn cancel_while_applying_never_replaces_an_inflight_request() {
    let mut display = Display::default();
    let now = Instant::now();
    let mut draft = Settings {
        hdr: true,
        ..Default::default()
    };
    display.hdr_available = true;
    display.change(&mut draft, Control::Apply, true);
    display.decide(Decision::Revert, now);
    assert_eq!(display.pending, Some(draft));
    assert!(display.acknowledge(true, now).is_none());
    assert_eq!(display.pending, Some(display.current));
    assert!(display.remaining(now).is_none());
}

#[test]
fn rejected_output_or_failed_save_never_persists_bad_preferences() {
    let now = Instant::now();
    let mut display = Display::default();
    let mut draft = Settings {
        vsync: false,
        ..Default::default()
    };
    display.change(&mut draft, Control::Apply, true);
    assert!(display.acknowledge(false, now).is_none());
    assert!(display.failed && !display.preview_active());
    let candidate = apply(&mut display, now);
    display.decide(Decision::Keep, now);
    display.finish_save(candidate, false);
    assert_eq!(display.pending, Some(Settings::default()));
    assert!(display.failed && !display.saved);
    display.acknowledge(false, now);
    let safe = display.pending.unwrap();
    assert_eq!(safe.resolution, Resolution::Hd);
    assert!(!safe.hdr && !safe.fullscreen);
    display.acknowledge(true, now);
    assert!(!display.preview_active() && display.pending.is_none() && display.failed);
}

#[test]
fn ordinary_changes_and_gamescope_do_not_require_a_display_trial() {
    let mut display = Display::default();
    let mut draft = Settings {
        show_performance: true,
        scene_quality: SceneQuality::Classic,
        ..Default::default()
    };
    display.change(&mut draft, Control::Apply, true);
    assert_eq!(display.acknowledge(true, Instant::now()), Some(draft));
    display.vulkan_max_anisotropy = Some(8);
    display.change(&mut draft, Control::Apply, true);
    assert!(!display.preview_active());
}
