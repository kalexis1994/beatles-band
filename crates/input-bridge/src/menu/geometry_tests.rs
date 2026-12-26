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
    assert!(matches!(idle.role, Role::SceneRow(false)));
    transform.tint = [0.94, 0.94, 0., 1.];
    transform.model[0][0] = 1.1;
    transform.model[2][2] = 1.1;
    vertices[12..16].fill(1);
    let focus = transform.label(&vertices, SCENE_FOCUS_FONT).unwrap();
    assert_eq!(idle.id, focus.id);
    assert_eq!(idle.bounds, focus.bounds);
    let layout = crate::menu::Layout::collect(&[focus]);
    assert_eq!(layout.hit([960. / 1920., 745. / 1080.]), Some(idle.id));
    assert!(transform.label(&vertices[1..], SCENE_FOCUS_FONT).is_none());
    transform.model[2][3] = -0.5;
    assert_ne!(
        transform.label(&vertices, SCENE_FOCUS_FONT).unwrap().id,
        idle.id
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
fn focus_pulse_cannot_move_the_hit_box() {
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
