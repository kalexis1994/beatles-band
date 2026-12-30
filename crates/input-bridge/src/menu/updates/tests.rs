use super::*;
fn active(ready: bool) -> Updates {
    let mut updates = Updates::default();
    updates.finish(
        ResultState::Checked(Some(Offer {
            version: "2.0.0".into(),
            bytes: 12345,
            ready,
            installed: true,
        })),
        Instant::now(),
    );
    updates
}

#[test]
fn notification_requires_a_menu_and_click_opens_the_same_page() {
    let mut updates = active(false);
    let mut layout = Layout::default();
    let now = Instant::now();
    updates.show(&mut layout, false, now);
    assert!(updates.view().is_none());
    updates.show(&mut layout, true, now);
    updates.show(&mut layout, true, now + Duration::from_secs(1));
    let bounds = artwork::toast(12).target().bounds;
    let point = [bounds.center_x(), bounds.center_y()];
    assert!(updates.toast_pointer(point, 1));
    assert!(updates.toast_pointer(point, 2));
    updates.show(&mut layout, true, now + Duration::from_secs(2));
    assert_eq!(layout.selected, DOWNLOAD);
    assert_eq!(layout.rows.len(), 2);
    updates.activate(BACK);
    updates.show(&mut layout, true, now + Duration::from_secs(3));
    assert!(updates.view().is_none());
}

#[test]
fn compact_notice_tracks_the_animated_artwork_and_frees_the_old_margin() {
    let mut updates = active(false);
    for step in [6, 12] {
        updates.toast_step = step;
        let bounds = artwork::toast(step).target().bounds;
        assert_eq!((bounds.width() * 1920.).round(), 481.);
        assert_eq!((bounds.height() * 1080.).round(), 105.);
        let left = bounds.center_x() - bounds.width() * 0.5;
        assert!(!updates.toast_pointer([left - 40. / 1920., bounds.center_y()], 0));
        assert!(updates.toast_pointer([left + 20. / 1920., bounds.center_y()], 0));
    }
}

#[test]
fn restart_requires_a_separate_confirmation_and_stale_download_clicks_are_ignored() {
    let mut updates = active(true);
    updates.open();
    assert_eq!(updates.primary(), Some(RESTART));
    assert!(updates.activate(DOWNLOAD).is_none());
    assert!(!updates.exit && updates.task.is_none());
    updates.finish(ResultState::Failed, Instant::now());
    assert_eq!(updates.primary(), Some(CHECK));
    assert!(updates.activate(RESTART).is_none());
    updates.finish(ResultState::Exit, Instant::now());
    assert!(updates.exit);
}

#[test]
fn checks_on_each_launch_and_rechecks_only_when_a_menu_is_eligible() {
    let mut updates = Updates::default();
    let now = Instant::now();
    assert!(updates.check_due(now));
    updates.finish(ResultState::Checked(None), now);
    assert!(!updates.check_due(now + CHECK_INTERVAL - Duration::from_millis(1)));
    let later = now + CHECK_INTERVAL;
    updates.show(&mut Layout::default(), false, later);
    assert!(updates.task.is_none() && updates.check_due(later));
    assert!(Updates::default().check_due(now));
}

#[test]
fn only_failed_checks_retry_automatically() {
    let now = Instant::now();
    for phase in [Phase::Checking, Phase::Downloading, Phase::Restarting] {
        let mut updates = Updates {
            phase,
            ..Default::default()
        };
        updates.finish(ResultState::Failed, now);
        assert!(!updates.check_due(now));
        assert_eq!(
            updates.check_due(now + RETRY_INTERVAL),
            phase == Phase::Checking
        );
    }
}

#[test]
fn a_transition_cannot_consume_the_notification_before_it_is_visible() {
    let mut updates = active(false);
    let mut layout = Layout::default();
    let now = Instant::now();
    updates.show(&mut layout, true, now);
    updates.show(&mut layout, false, now);
    let menu = now + TOAST_DURATION;
    updates.show(&mut layout, true, menu);
    updates.show(&mut layout, true, menu + Duration::from_secs(1));
    assert!(matches!(updates.view(), Some(View::Toast { .. })));
    updates.show(&mut layout, true, menu + TOAST_DURATION);
    updates.show(
        &mut layout,
        true,
        menu + TOAST_DURATION + Duration::from_secs(1),
    );
    assert!(updates.view().is_none());
}

#[test]
fn returning_to_gameplay_dismisses_the_page_without_applying() {
    let mut updates = active(true);
    updates.open();
    updates.show(&mut Layout::default(), false, Instant::now());
    assert!(!updates.opened && !updates.exit);
}

#[test]
fn localized_page_and_notice_render_without_assets() -> Result<(), resvg::usvg::Error> {
    use crate::ui_locale::{Labels, LocaleSource};
    for language in [*b"esl\0", *b"eng\0", *b"deu\0", *b"fre\0", *b"ita\0"] {
        let labels = Labels::new(LocaleSource {
            language,
            ..Default::default()
        });
        let mut updates = active(true);
        updates.toast_step = 12;
        let toast = updates.view();
        updates.open();
        for view in [toast, updates.view()].into_iter().flatten() {
            let svg = view.svg(&labels);
            assert!(svg.contains("2.0.0"));
            if matches!(view, View::Toast { .. }) {
                assert!(svg.contains("view-update-arrow"));
                assert!(!svg.contains('▶'));
            }
            resvg::usvg::Tree::from_str(&svg, &Default::default())?;
        }
    }
    Ok(())
}
