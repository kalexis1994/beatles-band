use super::*;

fn copy_input(attribute: u32) -> [u32; 4] {
    let source = 2 | (0x1b << 8);
    [
        1 << 30 | 63 << 15,
        1 << 22 | attribute << 8 | source >> 9,
        (source & 511) << 23,
        15 << 13 | 1,
    ]
}

#[test]
fn compact_inputs_select_the_same_slots_when_attributes_move() {
    let first = decode(&copy_input(8), 0x105).unwrap();
    let second = decode(&copy_input(12), 0x1003).unwrap();
    assert_eq!(first, second);
    assert_eq!(first[0], [1, 0, 0, 0]);
    assert_eq!(first[1][1], 34 | 0x1b << 10);
    assert!(decode(&copy_input(3), 0x105).is_none());
}

#[test]
fn dual_issue_preserves_masks_modifiers_and_write_order() {
    let mut words = copy_input(2);
    words[0] |= (1 << 21) | (1 << 26);
    words[1] |= (4 << 27) | (511 << 12);
    words[2] |= 1 << 5;
    words[3] |= (3 << 21) | (8 << 17) | (7 << 7);
    let program = decode(&words, 5).unwrap();
    assert_eq!(program[0][0], 2);
    assert_eq!(program[1][1] & (1 << 19), 1 << 19);
    assert_eq!(program[1][0] & 127, 65);
    let scalar = program[2];
    assert_eq!(scalar[0] & 63, 36);
    assert_eq!((scalar[0] >> 8) & 15, 8);
    assert_eq!((scalar[0] >> 12) & 63, 7);
    assert_eq!(scalar[0] >> 18, 31);
    assert_eq!(scalar[3] & 1023, 1023);
    assert_eq!(scalar[3] & (1 << 18), 1 << 18);
}

#[test]
fn rejects_partial_or_unsupported_programs_before_installing_them() {
    let mut instruction = copy_input(0);
    assert!(decode(&instruction[..3], 5).is_none());
    assert!(decode(&instruction.repeat(2), 5).is_none());
    for (word, bits) in [(0, 1 << 13), (1, 8 << 27), (1, 24 << 22), (3, 2)] {
        let mut invalid = instruction;
        invalid[word] |= bits;
        assert!(decode(&invalid, 5).is_none());
    }
    instruction[3] &= !1;
    let mut maximum = instruction.repeat(511);
    *maximum.last_mut().unwrap() |= 1;
    assert_eq!(decode(&maximum, 5).unwrap().len(), 512);
    maximum.splice(..0, instruction);
    assert!(decode(&maximum, 5).is_none());
}

#[test]
fn generic_layout_preserves_every_fixed_state_word() {
    let mut state = PipelineState {
        words: [0; 32],
        attribute_mask: 0x105,
    };
    state.words[11] = 1;
    state.words[12] = 1;
    state.words[19] = 1;
    let packed = layout(state).unwrap();
    assert_eq!(packed.attribute_mask, 7);
    assert_eq!(packed.words, state.words);
    state.words[18] = 3;
    assert!(layout(state).is_none());
    let source = shader(3);
    assert!(source.contains("attr2 : ATTR2"));
    assert!(source.contains("registers[34] = attr2;"));
    assert!(!source.contains("attr3"));
}
