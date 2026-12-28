use super::super::WIDTH;
use super::*;
use crate::ui_locale::LocaleSource;
use microphone_input::Endpoint;
use resvg::{tiny_skia, usvg};

#[test]
fn native_meter_anchors_follow_device_identity_across_layout_changes() {
    let mut mics = Selection::default();
    mics.update(
        [
            "Micrófono (PRO X 2 LIGHTSPEED)",
            "Ryzen HD Audio Controller Analog Stereo",
            "USB & <3>",
            "Other",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, name)| Endpoint {
            id: EndpointId(i as u64),
            name: name.into(),
            channels: 2,
        }),
    );
    let anchor = [180, 30];
    let labels = Labels::new(LocaleSource {
        language: *b"esl\0",
        ..Default::default()
    });
    for count in 0..=LIMIT {
        let view = Panel::new(&mics, [None; PORT_COUNT]);
        let svg = view.svg(anchor, &labels, None);
        assert_eq!(svg.contains("AGREGAR MICRÓFONO"), count < LIMIT);
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="1664" height="400">{svg}</svg>"#
        );
        let tree = usvg::Tree::from_str(&svg, &crate::render::ui_fonts()).unwrap();
        let mut image = tiny_skia::Pixmap::new(WIDTH, 400).unwrap();
        resvg::render(&tree, tiny_skia::Transform::identity(), &mut image.as_mut());
        for i in 0..LIMIT {
            let id = EndpointId(i as u64);
            let target = view.meter(anchor, id);
            assert_eq!(target.is_some(), i < count);
            if let Some([x, y]) = target {
                let moved = view.meter([anchor[0] + 24, anchor[1] + 51], id).unwrap();
                assert!((moved[0] - x - 24. / 1920.).abs() < 1e-5);
                assert!((moved[1] - y - 51. / 1080.).abs() < 1e-5);
            }
        }
        if count < LIMIT {
            assert!(mics.apply(mics.add().unwrap()));
        }
    }
}
