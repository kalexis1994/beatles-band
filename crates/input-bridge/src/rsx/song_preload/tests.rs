use super::*;

fn song(letter: u8) -> Song {
    let mut bytes = [0; 64];
    bytes[0] = letter;
    Song::parse(bytes).unwrap()
}

fn unused(_: &Path, _: SyncSender<u32>) {}

#[test]
fn playing_keeps_prepared_resources_but_cancels_remaining_work() {
    let mut stream = Stream::new(Path::new("unused"), "test");
    let selected = song(b'a');
    stream.song = Some(selected);
    let (sender, receiver) = mpsc::sync_channel(2);
    stream.receiver = Some(receiver);
    sender.send(1).unwrap();
    sender.send(2).unwrap();
    assert!(!stream.select(Stage::Loading(selected), unused));
    let mut seen = Vec::new();
    assert!(!stream.drain(|item| {
        seen.push(item);
        false
    }));
    assert_eq!(seen, [1]);
    assert!(!stream.select(Stage::Playing(selected), unused));
    assert!(sender.try_send(3).is_err());
    assert!(!stream.drain(|_| unreachable!()));
    assert!(stream.select(Stage::Idle, unused));
    assert!(stream.song.is_none());
}

#[test]
fn switching_songs_cannot_receive_the_previous_readers_results() {
    let mut stream = Stream::new(Path::new("unused"), "test");
    let (sender, receiver) = mpsc::sync_channel(1);
    stream.song = Some(song(b'a'));
    stream.receiver = Some(receiver);
    sender.send(7).unwrap();
    assert!(stream.select(Stage::Playing(song(b'b')), unused));
    assert_eq!(stream.song.unwrap().name(), "b");
    assert!(!stream.drain(|_| unreachable!()));
    assert!(sender.try_send(9).is_err());
}
