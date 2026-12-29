use super::*;
fn active(ready: bool) -> Updates {
    let mut updates = Updates::default();
    updates.finish(ResultState::Checked(Some(Offer {
        version: "2.0.0".into(),
        bytes: 12345,
        ready,
        installed: true,
    })));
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
fn restart_requires_a_separate_confirmation_and_stale_download_clicks_are_ignored() {
    let mut updates = active(true);
    updates.open();
    assert_eq!(updates.primary(), Some(RESTART));
    assert!(updates.activate(DOWNLOAD).is_none());
    assert!(!updates.exit && updates.task.is_none());
    updates.finish(ResultState::Failed);
    assert_eq!(updates.primary(), Some(CHECK));
    assert!(updates.activate(RESTART).is_none());
    updates.finish(ResultState::Exit);
    assert!(updates.exit);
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
