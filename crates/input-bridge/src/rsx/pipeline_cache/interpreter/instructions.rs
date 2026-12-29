// The draw reserves a second 8 KiB block. The first vector holds the
// instruction count, followed by up to 511 decoded operations.
const MAX_WORDS: usize = 512;
const END: u32 = 1;
const NO_TEMP: u32 = 63;
const NO_OUTPUT: u32 = 31;
pub(crate) type Program = Box<[[u32; 4]]>;

/// Source bits 0..9 select a register or constant, 10..17 hold the swizzle
/// (W first), then negate and absolute-value flags. Missing inputs must
/// never alias slot zero.
fn operand(field: u32, absolute: u32, selectors: u32, mask: u32) -> Option<u32> {
    let index = match field & 3 {
        2 => {
            let attribute = 1 << ((selectors >> 8) & 15);
            if mask & attribute == 0 {
                return None;
            }
            32 + (mask & (attribute - 1)).count_ones()
        }
        3 => 512 + ((selectors >> 12) & 511),
        _ => (field >> 2) & 31,
    };
    Some(index | (((field >> 8) & 511) << 10) | ((absolute & 1) << 19))
}

fn append(
    program: &mut Vec<[u32; 4]>,
    [control, selectors, pair, tail]: [u32; 4],
    mask: u32,
) -> Option<()> {
    let vector = (selectors >> 22) & 31;
    let scalar = selectors >> 27;
    let conditional = control & (1 << 13) != 0 && (control >> 10) & 7 != 7;
    // No relative addressing, texture fetches, branches or predication.
    // CC updates are dead when the entire program passes this check.
    if conditional || tail & 2 != 0 || !matches!(scalar, 0..=6 | 13..=16) {
        return None;
    }
    let sources = match vector {
        0 => 0,
        1 | 14 | 15 => 1,
        2 | 5..=7 | 9 | 10 => 3,
        3 => 5,
        4 => 7,
        _ => return None,
    };
    let fields = [
        (pair >> 23) | ((selectors & 255) << 9),
        (pair >> 6) & 0x1ffff,
        (tail >> 21) | ((pair & 63) << 11),
    ];
    let mut op = [0; 4];
    for (i, field) in fields.into_iter().enumerate() {
        if sources & (1 << i) != 0 || (i == 2 && scalar != 0) {
            op[i + 1] = operand(field, control >> (21 + i), selectors, mask)?;
        }
    }
    let output = (tail >> 2) & 31;
    let vector_owns_output = control & (1 << 30) != 0;
    let saturate = (control >> 26) & 1;
    // Vector and scalar writes occur in the same order as the translator.
    for (scalar_unit, opcode, temporary, lanes) in [
        (false, vector, (control >> 15) & 63, (tail >> 13) & 15),
        (true, scalar, (tail >> 7) & 63, (tail >> 17) & 15),
    ] {
        let destination = if scalar_unit != vector_owns_output {
            output
        } else {
            NO_OUTPUT
        };
        if opcode == 0 || lanes == 0 || (temporary == NO_TEMP && destination == NO_OUTPUT) {
            continue;
        }
        if program.len() >= MAX_WORDS {
            return None;
        }
        op[0] = opcode
            | (u32::from(scalar_unit) << 5)
            | (saturate << 6)
            | (lanes << 8)
            | (temporary << 12)
            | (destination << 18);
        program.push(op);
    }
    Some(())
}

pub(in crate::rsx::pipeline_cache) fn decode(code: &[u32], mask: u32) -> Option<Program> {
    if code.is_empty() || !code.len().is_multiple_of(4) || code.len() > 544 * 4 {
        return None;
    }
    let mut program = vec![[0; 4]];
    let mut position = 0;
    for (index, &words) in code.as_chunks::<4>().0.iter().enumerate() {
        if (words[3] & END != 0) != (index + 1 == code.len() / 4) {
            return None;
        }
        let start = program.len();
        append(&mut program, words, mask)?;
        for instruction in &program[start..] {
            if (instruction[0] >> 18) & 31 == 0 {
                position |= (instruction[0] >> 8) & 15;
            }
        }
    }
    if position != 15 {
        return None;
    }
    program[0][0] = (program.len() - 1) as u32;
    Some(program.into_boxed_slice())
}
