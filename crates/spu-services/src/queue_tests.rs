use super::*;

fn queue(direction: u32, read: u32, write: u32) -> QueueLine {
    let mut line = QueueLine { bytes: [0; 128] };
    line.write_word(POP, read);
    line.write_word(PUSH, write);
    line.write_word(8, MESSAGE_BYTES);
    line.write_word(12, DEPTH);
    line.write_word(0x14, 0x1000);
    line.write_word(0x1c, direction);
    line.write_word(0x74, 0x800);
    line
}

#[test]
fn full_empty_and_reserved_slots_do_not_commit() {
    for (push, read, write) in [
        (true, 152, 52),
        (false, 18, 18),
        (false, 2, !3),
        (true, !2, 4),
    ] {
        let mut line = queue(if push { 2 } else { 1 }, read, write);
        let original = line.bytes;
        assert_eq!(
            band_plan_transfer(&mut line, push, false).status,
            Status::Busy
        );
        assert_eq!(line.bytes, original);
    }
}

#[test]
fn push_wraps_and_wakes_reader() {
    let mut line = queue(2, 199, 199);
    line.bytes[READERS] = 1;
    let plan = band_plan_transfer(&mut line, true, false);
    assert_eq!(plan.status, Status::Transfer);
    assert_eq!(plan.slot_address, 0x1000 + 99 * MESSAGE_BYTES);
    assert_eq!((plan.taskset, plan.task), (0x800, 0));
    assert_eq!(line.word(PUSH), 0);
    assert_eq!(line.bytes[READERS], 0);
}

#[test]
fn only_consuming_a_reply_wakes_the_writer() {
    let mut line = queue(1, 101, 1);
    line.bytes[WRITERS] = 1;
    let original = line.bytes;
    let peek = band_plan_transfer(&mut line, false, true);
    assert_eq!(peek.status, Status::Transfer);
    assert_eq!(peek.taskset, 0);
    assert_eq!(line.bytes, original);
    let pop = band_plan_transfer(&mut line, false, false);
    assert_eq!(pop.slot_address, 0x1000 + MESSAGE_BYTES);
    assert_eq!(pop.taskset, 0x800);
    assert_eq!(line.word(POP), 102);
    assert_eq!(line.bytes[WRITERS], 0);
}

#[test]
fn checks_layout_and_address_span() {
    let mut line = queue(2, 0, 0);
    assert_eq!(
        band_plan_transfer(&mut line, false, false).status,
        Status::Delegate
    );
    line.write_word(0x14, u32::MAX - 64);
    assert_eq!(
        band_plan_transfer(&mut line, true, false).status,
        Status::Invalid
    );
}
