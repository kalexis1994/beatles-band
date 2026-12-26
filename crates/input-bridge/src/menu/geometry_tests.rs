use super::*;
const VERTEX: usize = STREAMED;
const QUAD: usize = VERTEX * 4;

#[test]
fn packed_scene_text_survives_an_atlas_swap_at_full_hd() {
    let mut transform = LabelTransform {
        model: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., -0.4]],
        clip: [[1., 0., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]],
        viewport: [0.475, -0.475, 0.5, 0.5],
        tint: [0.87, 0.87, 0.87, 1.],
        font_width: 1024,
        vertex_stride: PACKED as u32,
    };
    let mut vertices = [0; 4 * PACKED];
    for (offset, value) in [(0, -0.02_f32), (8, 0.03), (72, 0.02), (80, -0.03)] {
        vertices[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
    }
    let idle = transform.label(&vertices, SCENE_IDLE_FONT).unwrap();
    assert!(matches!(idle.role, Role::SceneRow));
    transform.tint = [0.94, 0.94, 0., 1.];
    transform.model[0][0] = 1.1;
    transform.model[2][2] = 1.1;
    vertices[12..16].fill(1);
    let focus = transform.label(&vertices, SCENE_FOCUS_FONT).unwrap();
    assert_eq!(idle.anchor, focus.anchor);
    assert_eq!(idle.bounds, focus.bounds);
    assert!(transform.label(&vertices[1..], SCENE_FOCUS_FONT).is_none());
    transform.model[2][3] = -0.5;
    assert_ne!(
        transform.label(&vertices, SCENE_FOCUS_FONT).unwrap().anchor,
        idle.anchor
    );
}

#[test]
fn hover_freezes_all_axis_focus_growth_and_atlas_width_changes() {
    let mut transform = LabelTransform {
        model: [[1.1, 0., 0., 0.], [0., 1.1, 0., 0.], [0., 0., 1.1, 0.]],
        clip: [[1., 0., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]],
        viewport: [0.5, -0.5, 0.5, 0.5],
        tint: [0.94, 0.94, 0., 1.],
        font_width: 1024,
        vertex_stride: PACKED as u32,
    };
    let previous = Bounds::between([0.4, 0.4], [0.6, 0.44]);
    let mut animated = Bounds::between([0.395, 0.498], [0.605, 0.542]);
    transform.stabilize(&mut animated, previous);
    assert!((animated.center_y() - 0.52).abs() < 1e-6);
    assert!((animated.width() - previous.width()).abs() < 1e-6);
    assert!((animated.height() - previous.height()).abs() < 1e-6);
    assert!((transform.model[0][0] * 0.21 / 1.1 - 0.2).abs() < 1e-6);
    assert!((transform.model[2][2] - 1.).abs() < 1e-6);
}

#[test]
fn focus_pulse_does_not_change_stabilized_draw_extent() {
    let mut transform = LabelTransform {
        model: [[1.1, 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1.1, 0.]],
        clip: [[1., 0., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 10.]],
        viewport: [0.5, -0.5, 0.5, 0.5],
        tint: [1., 1., 0., 1.],
        font_width: 1024,
        vertex_stride: VERTEX as u32,
    };
    let mut quad = [0; QUAD * 2];
    for (index, value) in [
        (0, -0.4f32),
        (8, 0.5),
        (VERTEX * 2, 0.4),
        (VERTEX * 2 + 8, -0.5),
    ] {
        quad[index..index + 4].copy_from_slice(&value.to_be_bytes());
    }
    let font = 0x639f949d98da27d1;
    let original = transform.label(&quad, font).unwrap();
    transform.model[0][0] = 1.07;
    assert_eq!(
        original.bounds,
        transform.label(&quad, font).unwrap().bounds
    );
    assert!(transform.label(&quad, 0).is_none());
    assert!(transform.label(&quad[..QUAD - 1], font).is_none());
}

#[test]
fn dialog_hover_uses_the_parent_scale_even_when_first_draw_is_mid_pulse() {
    use crate::menu::{HoverStyle, Menu, PointerEvent, interaction_tests::layout};

    let mut menu = Menu::default();
    let mut panel = layout(1, 0);
    panel.rows[0].scale = [0.85, 0.9];
    let row = panel.rows[0];
    menu.publish(panel);
    menu.pointer_event([0.5, 0.57], PointerEvent::Move);
    let label = || Label {
        role: Role::Row,
        anchor: row.anchor,
        bounds: row.bounds,
    };
    let mut transform = LabelTransform {
        model: [[1.1, 0., 0., 0.], [0., 1.1, 0., 0.], [0., 0., 1.1, 0.55]],
        clip: [[0.; 4]; 3],
        viewport: [0.; 4],
        tint: [1.; 4],
        font_width: 1024,
        vertex_stride: PACKED as u32,
    };
    for (y, expected, pulse) in [
        (0.57, HoverStyle::Highlight, 1.10),
        (0.64, HoverStyle::Idle, 1.07),
        (0.57, HoverStyle::Highlight, 1.02),
    ] {
        menu.pointer_event([0.5, y], PointerEvent::Move);
        for axis in 0..3 {
            transform.model[axis][axis] = pulse;
        }
        assert_eq!(menu.draw(label(), &mut transform), expected);
        assert_eq!([transform.model[0][0], transform.model[2][2]], row.scale);
        assert_eq!(transform.model[2][3], row.anchor[2]);
    }
    menu.cancel();
    transform.model[0][0] = 1.1;
    assert_eq!(menu.draw(label(), &mut transform), HoverStyle::Original);
    assert_eq!(transform.model[0][0], 1.1);
}
