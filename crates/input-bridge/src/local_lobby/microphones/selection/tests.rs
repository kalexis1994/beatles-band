use super::*;

fn inputs(keys: &[u64]) -> impl Iterator<Item = Endpoint> {
    keys.iter().map(|&id| Endpoint {
        id: EndpointId(id),
        name: "USB microphone".into(),
        channels: 2,
    })
}

#[test]
fn one_physical_device_cannot_fill_two_rows_even_with_stereo_channels() {
    let mut mics = Selection::default();
    assert_eq!(mics.add(), None);
    mics.update(inputs(&[1, 1]));
    assert_eq!(mics.add(), Some(Command::Add(EndpointId(1))));
    assert!(mics.apply(Command::Add(EndpointId(1))));
    assert_eq!(mics.add(), None);
    assert!(!mics.apply(Command::Add(EndpointId(1))));
    mics.update(inputs(&[1, 2, 3, 4]));
    assert!(mics.apply(Command::Add(EndpointId(2))));
    assert!(mics.apply(Command::Add(EndpointId(3))));
    assert_eq!(mics.add(), None);
    assert!(!mics.apply(Command::Add(EndpointId(4))));
    let switch = mics.switch(EndpointId(2), Direction::Right).unwrap();
    assert!(mics.apply(switch));
    assert_eq!(
        mics.slots.iter().map(|e| e.id.0).collect::<Vec<_>>(),
        [1, 4, 3]
    );
    assert!(!mics.apply(switch));
    assert!(!mics.apply(Command::Switch(
        EndpointId(1),
        Direction::Left,
        EndpointId(3)
    )));
}

#[test]
fn disconnect_preserves_identity_and_never_redirects_to_the_new_default() {
    let mut mics = Selection::default();
    mics.update(inputs(&[1, 2]));
    assert!(mics.apply(Command::Add(EndpointId(1))));
    let pending = mics.switch(EndpointId(1), Direction::Right).unwrap();
    mics.update(inputs(&[3]));
    assert!(!mics.apply(pending));
    assert!(!mics.connected(EndpointId(1)));
    assert_eq!(mics.slots[0].id, EndpointId(1));
    mics.update(inputs(&[1, 3]));
    assert!(mics.connected(EndpointId(1)));
    let switched = mics.switch(EndpointId(1), Direction::Left).unwrap();
    assert!(mics.apply(switched));
    assert!(mics.apply(Command::Remove(EndpointId(3))));
    assert!(mics.slots.is_empty());
}
