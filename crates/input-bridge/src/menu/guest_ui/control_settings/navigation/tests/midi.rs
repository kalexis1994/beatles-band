use super::*;
use crate::{midi_inputs::Endpoint, midi_profiles::Assignment};
use MidiControl::{Input as Port, Instrument, Mode, Reset};

fn editor(count: usize) -> (Input, Navigation) {
    let mut nav = Navigation::default();
    nav.open(Tab::Midi);
    nav.midi.inputs = (0..count)
        .map(|i| Endpoint {
            key: format!("port-{i}"),
            name: format!("MIDI {}", i + 1),
        })
        .collect();
    (Input::default(), nav)
}

fn click(nav: &mut Navigation, input: &mut Input, control: MidiControl) {
    let item = Item::Midi(control);
    assert!(nav.rows(input).iter().any(|(row, _)| *row == item));
    nav.focus(input, Some(item));
    nav.activate(input);
}

#[test]
fn midi_pointer_arrows_change_their_owner_in_opposite_directions() {
    use crate::menu::layout::{Bounds, Target};
    let (mut input, mut nav) = editor(1);
    click(&mut nav, &mut input, Port(0));
    let owner = Item::Midi(Instrument(None));
    let mut targets = Vec::new();
    super::super::super::midi_arrows::project(
        &mut Default::default(),
        &mut targets,
        owner,
        Target {
            id: 811,
            bounds: Bounds::between([0.3, 0.4], [0.7, 0.45]),
            action: None,
            anchor: [0.; 3],
            scale: [1.; 2],
        },
        true,
        0.024,
    );
    nav.focus(&mut input, Some(owner));
    nav.arrow = Some(targets[0].0.id);
    nav.activate(&mut input);
    assert_eq!(input.midi_profiles["port-0"].all, Assignment::Drums);
    nav.arrow = Some(targets[1].0.id);
    nav.activate(&mut input);
    assert!(!input.midi_profiles.contains_key("port-0"));
}

#[test]
fn both_modes_keep_their_settings_and_devices_are_independent() {
    let (mut input, mut nav) = editor(2);
    tap(&mut nav, &mut input, Button::Down);
    tap(&mut nav, &mut input, Button::Cross);
    assert_eq!(nav.selected, Some(Item::Midi(Mode)));
    tap(&mut nav, &mut input, Button::Down);
    tap(&mut nav, &mut input, Button::Left);
    assert_eq!(input.midi_profiles["port-0"].all, Assignment::Drums);
    click(&mut nav, &mut input, Mode);
    click(&mut nav, &mut input, Instrument(Some(0)));
    click(&mut nav, &mut input, Instrument(Some(9)));
    tap(&mut nav, &mut input, Button::Left);
    tap(&mut nav, &mut input, Button::Left);
    click(&mut nav, &mut input, Instrument(Some(15)));
    tap(&mut nav, &mut input, Button::Right);
    let profile = input.midi_profiles["port-0"];
    assert!(profile.per_channel);
    assert_eq!(profile.channels[0], Assignment::Guitar);
    assert_eq!(profile.channels[9], Assignment::Drums);
    assert_eq!(profile.channels[15], Assignment::Bass);
    assert_eq!(profile.channels[1], Assignment::Off);
    assert!(input.controls_changed);
    click(&mut nav, &mut input, Mode);
    assert_eq!(input.midi_profiles["port-0"].all, Assignment::Drums);
    click(&mut nav, &mut input, Mode);
    assert_eq!(input.midi_profiles["port-0"], profile);
    assert!(nav.back(&mut input));
    assert_eq!(nav.selected, Some(Item::Midi(Port(0))));
    click(&mut nav, &mut input, Port(1));
    click(&mut nav, &mut input, Instrument(None));
    assert_eq!(input.midi_profiles["port-1"].all, Assignment::Guitar);
    click(&mut nav, &mut input, Reset);
    assert!(!input.midi_profiles.contains_key("port-1"));
    assert_eq!(input.midi_profiles["port-0"], profile);
}

#[test]
fn spanish_channel_rows_have_distinct_targets_and_reject_stale_edits() {
    use crate::ui_locale::{Labels, LocaleSource};
    let (mut input, mut nav) = editor(1);
    input.labels = Labels::new(LocaleSource {
        language: *b"esl\0",
        ..Default::default()
    })
    .into();
    click(&mut nav, &mut input, Port(0));
    click(&mut nav, &mut input, Mode);
    input.controls_changed = false;
    nav.change_midi(&mut input, Instrument(None), true);
    nav.change_midi(&mut input, Instrument(Some(16)), true);
    assert!(!input.controls_changed);
    let rows = nav.rows(&input);
    for index in 0..16 {
        let id = Item::Midi(Instrument(Some(index)));
        let mut matches = rows.iter().filter(|(item, _)| *item == id);
        let text = &matches.next().unwrap().1;
        assert_eq!(text, "NINGUNO");
        let page = super::super::super::page::compose(&input, &nav, rows.clone());
        assert!(page.iter().any(|label| matches!(label.role, super::super::super::page::Role::MidiCaption(owner) if owner == id)
            && label.text == format!("CANAL {:02}",index+1)));
        assert!(matches.next().is_none());
    }
}

#[test]
fn reorder_retains_the_editor_and_disconnect_never_edits_the_replacement() {
    let (mut input, mut nav) = editor(9);
    click(&mut nav, &mut input, MidiControl::More);
    click(&mut nav, &mut input, Port(8));
    nav.midi.inputs.swap(0, 8);
    nav.reconcile_midi(&mut input);
    click(&mut nav, &mut input, Instrument(None));
    assert_eq!(input.midi_profiles["port-8"].all, Assignment::Guitar);
    assert!(nav.back(&mut input));
    assert_eq!(nav.first, 0);
    assert_eq!(nav.selected, Some(Item::Midi(Port(0))));
    nav.activate(&mut input);
    nav.midi.inputs.remove(0);
    nav.reconcile_midi(&mut input);
    assert_eq!(nav.selected, Some(Item::Tab(Tab::Midi)));
    assert!(nav.midi_endpoint().is_none());
    nav.change_midi(&mut input, Instrument(None), true);
    assert_eq!(input.midi_profiles.len(), 1);
}

#[test]
fn midi_grid_exposes_both_columns_for_every_action_and_restores_routing_focus() {
    use crate::midi_bindings::{Bank, Bindings};
    let (mut input, mut nav) = editor(2);
    click(&mut nav, &mut input, Port(1));
    click(&mut nav, &mut input, MidiControl::Assign);
    let items: Vec<_> = nav.rows(&input).into_iter().map(|(id, _)| id).collect();
    assert_eq!(
        items.iter().filter(|item| item.binding()).count(),
        Bindings::COUNT
    );
    assert_eq!(
        nav.selected,
        Some(Item::Midi(MidiControl::Binding(Bank::General, 0)))
    );
    tap(&mut nav, &mut input, Button::Right);
    assert_eq!(nav.column, Column::Alternate);
    for _ in 1..Bindings::COUNT {
        tap(&mut nav, &mut input, Button::Down);
        nav.scroll(&mut input, &items);
    }
    assert_eq!(
        nav.selected,
        Some(Item::Midi(MidiControl::Binding(Bank::Drums, 7)))
    );
    assert_eq!(nav.first, Bindings::COUNT - VISIBLE);
    tap(&mut nav, &mut input, Button::Left);
    assert_eq!(nav.column, Column::Primary);
    tap(&mut nav, &mut input, Button::Circle);
    assert_eq!(nav.selected, Some(Item::Midi(MidiControl::Assign)));
    assert_eq!(nav.midi_endpoint().unwrap().key, "port-1");
    assert!(!nav.midi_bindings);
    assert!(!input.controls_changed);
}

#[test]
fn both_whammy_cells_round_trip_through_the_native_grid() {
    use crate::midi_bindings::{Bank, WHAMMY};
    let (mut input, mut nav) = editor(1);
    click(&mut nav, &mut input, Port(0));
    click(&mut nav, &mut input, MidiControl::Assign);
    let whammy = Item::Midi(MidiControl::Binding(Bank::Strings, WHAMMY));
    assert!(nav.rows(&input).iter().any(|(item, _)| *item == whammy));
    nav.focus(&mut input, Some(whammy));
    tap(&mut nav, &mut input, Button::Right);
    assert_eq!(nav.selected, Some(whammy));
    assert_eq!(nav.column, Column::Alternate);
    tap(&mut nav, &mut input, Button::Left);
    assert_eq!(nav.column, Column::Primary);
}
