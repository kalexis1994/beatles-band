//! Only port-owned cell IDs are accepted here. A cell is identified by
//! instrument, action and column, independent of scrolling and projection.
use super::{Item, Navigation, navigation::MidiControl};
use crate::midi_bindings::{Bank, Bindings};
use crate::{
    Input,
    binding_grid::{Grid, Row, VISIBLE},
    instrument_bindings::InstrumentKeys,
    keyboard_settings::Column,
    menu::layout::{Bounds, Layout, Target},
};

const CELL_TAG: u32 = 0xf100_0000;

pub(super) fn is_cell(id: u32) -> bool {
    id & 0xffff_0000 == CELL_TAG
}

pub(super) fn decode(id: u32) -> Option<(Item, Column)> {
    if !is_cell(id) {
        return None;
    }
    if id >> 12 & 15 >= crate::local_lobby::PORT_COUNT as u32 {
        return None;
    }
    let group = (id >> 8 & 15) as usize;
    let index = ((id & 255) >> 1) as usize;
    let column = if id & 1 == 0 {
        Column::Primary
    } else {
        Column::Alternate
    };
    if group >= 2 {
        if id >> 12 & 15 != 0 {
            return None;
        }
        let bank = *Bank::ALL.get(group - 2)?;
        bank.has_action(index).then_some(())?;
        return Some((Item::Midi(MidiControl::Binding(bank, index)), column));
    }
    let keys = [InstrumentKeys::Strings, InstrumentKeys::Drums][group];
    (index < keys.defaults().len()).then_some((Item::Key(keys, index), column))
}

pub(super) fn project(
    input: &Input,
    nav: &Navigation,
    layout: &mut Layout,
    columns: [Option<f32>; 2],
    actions: &[(Item, Target)],
    alphas: [u8; VISIBLE],
    capture: Option<Bounds>,
) -> Option<Grid> {
    let port = nav.editing_port();
    let first = columns[0]?;
    let (columns, half_width, count) = if port.is_some() {
        let span = first - actions.first()?.1.bounds.center_x();
        ([first, first], span * 0.38, 1)
    } else {
        let second = columns[1]?;
        ([first, second], (second - first) * 0.44, 2)
    };
    let pitch = actions
        .windows(2)
        .map(|rows| rows[1].1.bounds.center_y() - rows[0].1.bounds.center_y())
        .reduce(f32::min)?;
    if actions.len() != VISIBLE
        || !(0.001..0.25).contains(&pitch)
        || !(0.001..0.5).contains(&half_width)
        || !columns.iter().all(|x| (0.0..=1.0).contains(x))
    {
        return None;
    }
    let mut grid = Grid {
        columns: columns.map(|x| (x * 1920.).round() as i32),
        rows: [Row::default(); VISIBLE],
        focus: None,
        listening: input.capturing(),
        cancel_anchor: capture.map(|bounds| {
            let end = bounds.center_x() + bounds.width() * 0.5;
            [
                (end * 1920.).round() as i32,
                (bounds.center_y() * 1080.).round() as i32,
            ]
        }),
        track_x: ((if port.is_some() {
            first + (first - actions.first()?.1.bounds.center_x()) * 0.60
        } else {
            columns[1] + (columns[1] - first) * 0.47
        }) * 1920.)
            .round() as i32,
        action_left: actions
            .iter()
            .map(|(_, target)| {
                let bounds = target.bounds;
                ((bounds.center_x() - bounds.width() * 0.5) * 1920.).round() as i32
            })
            .min()?,
        bar_hot: input.binding_scroll.hot,
        midi: nav.midi_bindings,
        gamepad: port.map(|port| input.lobby.profiles.prompts(port)),
        first: nav.first,
        total: if nav.midi_bindings {
            Bindings::COUNT
        } else {
            InstrumentKeys::Strings.defaults().len() + InstrumentKeys::Drums.defaults().len()
        },
    };
    for (i, &(item, target)) in actions.iter().enumerate() {
        let (group, index, keys) = match item {
            Item::Midi(MidiControl::Binding(bank, index)) if nav.midi_bindings => {
                let key = &nav.midi_endpoint()?.key;
                let pair = input
                    .midi_profiles
                    .get(key)
                    .map(|profile| profile.bindings)
                    .unwrap_or_default()
                    .rows(bank)
                    .get(index)
                    .copied()?;
                (
                    bank as u32 + 2,
                    index,
                    pair.map(|key| key.map_or(0, |trigger| trigger.glyph_code())),
                )
            }
            Item::Key(group, index) if !nav.midi_bindings => {
                let keys = if let Some(port) = port {
                    let button = if let Some(layout) = input.lobby.profiles.layout(port) {
                        *layout.buttons(group).get(index)?
                    } else {
                        group.button(index)? as u16
                    };
                    [button, 0]
                } else {
                    *input.keyboard.keys(group).get(index)?
                };
                (group as u32, index, keys)
            }
            _ => return None,
        };
        let y = target.bounds.center_y();
        grid.rows[i] = Row {
            opacity: alphas[i],
            y: (y * 1080.).round() as i32,
            keys,
        };
        for (column, x) in columns.into_iter().take(count).enumerate() {
            let id = CELL_TAG
                | ((port.unwrap_or_default() as u32) << 12)
                | (group << 8)
                | ((index as u32) << 1)
                | column as u32;
            let bounds = Bounds::between(
                [x - half_width, y - pitch * 0.48],
                [x + half_width, y + pitch * 0.48],
            );
            layout.rows.push(Target {
                id,
                bounds,
                ..target
            });
            if nav.selected == Some(item) && nav.column as usize == column {
                grid.focus = Some((i, column));
                layout.selected = id;
            }
        }
    }
    Some(grid)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn midi_cells_keep_their_bank_action_and_column_after_resizing() {
        let mut nav = Navigation::default();
        let mut input = Input::default();
        nav.selected = Some(Item::Tab(super::super::navigation::Tab::Midi));
        nav.activate(&mut input);
        nav.midi.inputs.push(crate::midi_inputs::Endpoint {
            key: "kit".into(),
            name: "KIT".into(),
        });
        nav.focus(&mut input, Some(Item::Midi(MidiControl::Input(0))));
        nav.activate(&mut input);
        nav.focus(&mut input, Some(Item::Midi(MidiControl::Assign)));
        nav.activate(&mut input);
        let mut ids = Vec::new();
        for scale in [0.8, 1.] {
            let rows: Vec<_> = (0..VISIBLE)
                .map(|row| {
                    let y = 0.22 + scale * 0.04 * row as f32;
                    let target = Target {
                        id: row as u32,
                        bounds: Bounds::between([0.21, y - 0.01], [0.31, y + 0.01]),
                        action: None,
                        anchor: [0.; 3],
                        scale: [scale; 2],
                    };
                    (Item::Midi(MidiControl::Binding(Bank::General, row)), target)
                })
                .collect();
            let mut layout = Layout::default();
            let columns = [Some(0.5), Some(0.5 + scale * 0.21)];
            let grid = project(
                &input,
                &nav,
                &mut layout,
                columns,
                &rows,
                [255; VISIBLE],
                None,
            )
            .unwrap();
            assert!(grid.midi);
            let mut projected = Vec::new();
            for (i, row) in grid.rows.iter().enumerate() {
                for (j, column) in [Column::Primary, Column::Alternate].into_iter().enumerate() {
                    let id = layout
                        .hit([grid.columns[j] as f32 / 1920., row.y as f32 / 1080.])
                        .unwrap();
                    assert_eq!(decode(id), Some((rows[i].0, column)));
                    projected.push(id);
                }
            }
            if !ids.is_empty() {
                assert_eq!(ids, projected);
            }
            ids = projected;
        }
    }

    #[test]
    fn projected_labels_and_icons_move_together_without_changing_identity() {
        let input = Input::default();
        let mut nav = Navigation::default();
        nav.selected = Some(Item::Key(InstrumentKeys::Strings, 2));
        nav.column = Column::Alternate;
        for offset in [0., 0.07] {
            let mut layout = Layout::default();
            let rows: Vec<_> = (0..VISIBLE)
                .map(|i| {
                    let y = 0.3 + i as f32 * 0.04 + offset;
                    (
                        Item::Key(InstrumentKeys::Strings, i),
                        Target {
                            id: i as u32,
                            bounds: Bounds::between([0.2, y - 0.01], [0.4, y + 0.01]),
                            action: None,
                            anchor: [0.; 3],
                            scale: [1.; 2],
                        },
                    )
                })
                .collect();
            let columns = [Some(0.5 + offset), Some(0.7 + offset)];
            let grid = project(
                &input,
                &nav,
                &mut layout,
                columns,
                &rows,
                [255; VISIBLE],
                None,
            )
            .unwrap();
            assert_eq!(grid.focus, Some((2, 1)));
            assert_eq!(layout.rows.len(), 2 * VISIBLE);
            for (i, row) in grid.rows.iter().enumerate() {
                for (j, column) in [Column::Primary, Column::Alternate].into_iter().enumerate() {
                    let center = [grid.columns[j] as f32 / 1920., row.y as f32 / 1080.];
                    let hit = layout.hit(center).unwrap();
                    assert_eq!(
                        decode(hit),
                        Some((Item::Key(InstrumentKeys::Strings, i), column))
                    );
                    assert_eq!(hit == layout.selected, (i, j) == (2, 1));
                }
            }
            let mut svg = String::from(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1080">"#,
            );
            grid.draw(&mut svg);
            svg.push_str("</svg>");
            assert!(!svg.contains("<text"));
            assert!(resvg::usvg::Tree::from_str(&svg, &Default::default()).is_ok());
        }
        assert_eq!(decode(0x12345678), None);
        assert_eq!(decode(CELL_TAG | 255), None);
    }
}
