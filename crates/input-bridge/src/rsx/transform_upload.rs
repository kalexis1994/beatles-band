//! Apply contiguous NV4097 packets without changing scalar fallback state.
#[allow(unsafe_code)]
mod bridge;

const REGISTERS: usize = 16384;
const PROGRAM_WORDS: usize = 544 * 4;
const CONSTANT_WORDS: usize = 512 * 4;
const PROGRAM: usize = 0x0b80 / 4;
const PROGRAM_ID: usize = 0x1e9c / 4;
const CONSTANT_ID: usize = 0x1efc / 4;
const CONSTANT: usize = 0x1f00 / 4;
const WINDOW: usize = 32;

struct TransformState<'a> {
    registers: &'a mut [u32; REGISTERS],
    writes: &'a mut [u32; REGISTERS],
    program: &'a mut [u32; PROGRAM_WORDS],
    constants: &'a mut [u32; CONSTANT_WORDS],
}

impl TransformState<'_> {
    fn upload(&mut self, method: u32, words: &[[u8; 4]]) -> bool {
        if !method.is_multiple_of(4) || words.is_empty() || words.len() > WINDOW + 1 {
            return false;
        }
        let first = method as usize / 4;
        let end = first + words.len();
        let is_program = first >= PROGRAM && end <= PROGRAM + WINDOW;
        let (destination, slot, lane, skip) = if is_program {
            // Only a completed W component advances the program cursor.
            (
                &mut self.program[..],
                self.registers[PROGRAM_ID],
                (first - PROGRAM) % 4,
                0,
            )
        } else if first >= CONSTANT_ID && end <= CONSTANT + WINDOW && end > CONSTANT {
            // A constant packet may carry its own base in the first word.
            if first == CONSTANT_ID {
                (&mut self.constants[..], u32::from_be_bytes(words[0]), 0, 1)
            } else {
                (
                    &mut self.constants[..],
                    self.registers[CONSTANT_ID],
                    first - CONSTANT,
                    0,
                )
            }
        } else {
            return false;
        };
        let start = u64::from(slot) * 4 + lane as u64;
        let length = words.len() - skip;
        if start + length as u64 > destination.len() as u64 {
            return false;
        }
        let registers = &mut self.registers[first..end];
        for (register, &word) in registers.iter_mut().zip(words) {
            *register = u32::from_be_bytes(word);
        }
        for writes in &mut self.writes[first..end] {
            *writes = writes.wrapping_add(1);
        }
        let start = start as usize;
        destination[start..start + length].copy_from_slice(&registers[skip..]);
        if is_program {
            self.registers[PROGRAM_ID] += ((lane + length) / 4) as u32;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_windows_preserve_lane_and_cursor_semantics() {
        let mut state = TransformState {
            registers: &mut [0; REGISTERS],
            writes: &mut [0; REGISTERS],
            program: &mut [0; PROGRAM_WORDS],
            constants: &mut [0; CONSTANT_WORDS],
        };
        let words = [7_u32, 8, 9, 10].map(u32::to_be_bytes);
        state.registers[PROGRAM_ID] = 3;
        state.writes[PROGRAM + 7] = u32::MAX;
        assert!(state.upload(0x0b9c, &words));
        assert_eq!(&state.program[15..19], &[7, 8, 9, 10]);
        assert_eq!(state.registers[PROGRAM_ID], 4);
        assert_eq!(state.writes[PROGRAM + 7], 0);
        assert!(state.upload(0x1efc, &words));
        assert!(state.upload(0x1f1c, &words));
        assert_eq!(state.registers[CONSTANT_ID], 7);
        assert_eq!(&state.constants[28..32], &[8, 9, 10, 0]);
        assert_eq!(&state.constants[35..39], &[7, 8, 9, 10]);
    }

    #[test]
    fn rejected_packets_have_no_side_effects() {
        let mut state = TransformState {
            registers: &mut [0; REGISTERS],
            writes: &mut [0; REGISTERS],
            program: &mut [0; PROGRAM_WORDS],
            constants: &mut [0; CONSTANT_WORDS],
        };
        let words = [u32::MAX, 1, 2, 3].map(u32::to_be_bytes);
        for method in [0x0b81, 0x0bfc, 0x1efc, 0x1f78, 0x1808, u32::MAX] {
            assert!(!state.upload(method, &words));
        }
        assert!(!state.upload(0x1f00, &[]));
        assert!(!state.upload(0x1f00, &[[0; 4]; 33]));
        assert!(
            state
                .registers
                .iter()
                .chain(state.writes.iter())
                .chain(state.program.iter())
                .chain(state.constants.iter())
                .all(|&word| word == 0)
        );
    }
}
