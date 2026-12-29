//! Translate a bounded straight-line RSX vertex program into instructions
//! consumed by the precompiled vertex interpreter. Reject the entire program
//! if any operand, side effect or control transfer is unsupported.
mod instructions;
pub(super) use instructions::{Program, decode};

use super::PipelineState;
use std::fmt::Write;

const MAX_ATTRIBUTES: u32 = 6;
pub(super) const MAX_PIPELINES: usize = 96;

/// Compact fetch packs float4 inputs in ascending attribute order. The
/// interpreter uses physical slot indices so equal strides can share a PSO.
pub(super) fn layout(state: PipelineState) -> Option<PipelineState> {
    let count = state.attribute_mask.count_ones();
    if !(2..=MAX_ATTRIBUTES).contains(&count)
        || state.words[11] == 0
        || state.words[12] == 0
        || state.words[18] != 0
        || state.words[19] != 1
    {
        return None;
    }
    Some(PipelineState {
        attribute_mask: (1 << count) - 1,
        ..state
    })
}

pub(super) fn shader(count: u32) -> String {
    let mut parameters = String::new();
    let mut loads = String::new();
    for slot in 0..count {
        if slot > 0 {
            parameters.push_str(", ");
        }
        let _ = write!(parameters, "float4 attr{slot} : ATTR{slot}");
        let _ = writeln!(loads, "    registers[{}] = attr{slot};", 32 + slot);
    }
    include_str!("interpreter/vertex.hlsl")
        .replace("INPUT_PARAMETERS", &parameters)
        .replace("LOAD_INPUTS", &loads)
}

#[cfg(test)]
mod tests;
