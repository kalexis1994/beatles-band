//! Vertex input analysis depends only on instruction bytes. Branch values,
//! texture bindings and the rest of the pipeline remain draw-specific.
use super::Translations;
use std::collections::HashMap;

const INSTRUCTION_BYTES: usize = 16;
const MAX_INSTRUCTIONS: usize = 544;
const MAX_PROGRAMS: usize = 256;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Analysis {
    key: u64,
    inputs: u32,
    texture_units: u32,
    uses_branch_bits: u32,
    instructions: u32,
}

#[derive(Default)]
pub(super) struct Programs(HashMap<Box<[u8]>, Analysis>);

impl Programs {
    fn resolve(&mut self, bytes: &[u8], analyze: impl FnOnce() -> Analysis) -> Analysis {
        if let Some(&analysis) = self.0.get(bytes) {
            return analysis;
        }
        let result = analyze();
        if self.0.len() < MAX_PROGRAMS {
            self.0.insert(bytes.into(), result);
        }
        result
    }
}

/// # Safety
/// The renderer owns the session and lends exactly the current instruction
/// stream. The SDK callback is synchronous and cannot reenter the session.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_vertex_program(
    session: Option<&mut Translations>,
    code: *const u8,
    instructions: u32,
    analyze: extern "C" fn(*const u8, u32) -> Analysis,
) -> Analysis {
    if code.is_null() || !(1..=MAX_INSTRUCTIONS).contains(&(instructions as usize)) {
        return Analysis {
            inputs: 0xffff,
            ..Analysis::default()
        };
    }
    let Some(session) = session else {
        return analyze(code, instructions);
    };
    // SAFETY: the SDK measured the program inside its fixed instruction bank.
    let bytes =
        unsafe { std::slice::from_raw_parts(code, instructions as usize * INSTRUCTION_BYTES) };
    session
        .vertex_programs
        .resolve(bytes, || analyze(code, instructions))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rewritten_slot_or_changed_program_length_requires_fresh_analysis() {
        assert_eq!(size_of::<Analysis>(), 24);
        let mut programs = Programs::default();
        let mut code = [1; 32];
        let first = Analysis {
            key: 7,
            inputs: 3,
            instructions: 2,
            ..Analysis::default()
        };
        assert_eq!(programs.resolve(&code, || first), first);
        assert_eq!(programs.resolve(&code, || unreachable!()), first);
        code[31] = 2;
        let next = Analysis { inputs: 5, ..first };
        assert_eq!(programs.resolve(&code, || next), next);
        assert_eq!(
            programs.resolve(&code[..16], Analysis::default),
            Analysis::default()
        );
    }
}
