//! Lower the translator's buffered, full-precision fragment expressions.
//! Work on the final recipe so texture transforms and injected passes cannot
//! silently become ordinary samples. An unknown expression rejects the draw.
mod expression;
use super::interpreter::Program;

pub(super) const SHADER: &str = include_str!("pixel_interpreter/pixel.hlsl");
const MAX_OPERATIONS: usize = 96;
const MAX_CONSTANTS: u32 = 64;

fn constant_count(header: &str) -> Option<u32> {
    let (prefix, rest) = header.split_once("float4 fp_constants[")?;
    if !prefix.starts_with("struct PSInput {")
        || !prefix.ends_with("cbuffer PSConstants : register(b1) {\n    ")
        || !prefix.contains("#define _rsx_inv_w(p) (1.0 / (p).w)\n")
        || prefix.contains("#define RSX_FRAGCOORD_W_IS_RCP")
        || prefix.contains("#define input")
        || !rest.ends_with("float4 cc0 = (float4)0; float4 cc1 = (float4)0;\n")
    {
        return None;
    }
    let count = rest.split_once("];")?.0.parse().ok()?;
    (1..=MAX_CONSTANTS).contains(&count).then_some(count)
}

// Only target zero is bound. Other plain color exports can be discarded.
fn exports_color(mut tail: &str) -> bool {
    for (target, register) in [0, 2, 3, 4].into_iter().enumerate() {
        let export = format!(
            "    float4 _o{target} = r[{register}];\n    _out.t{target} = (_o{target} == _o{target}) ? _o{target} : (float4)0;\n"
        );
        let Some(rest) = tail.strip_prefix(&export) else {
            return false;
        };
        if rest.trim_end() == "    return _out;\n}" {
            return true;
        }
        tail = rest;
    }
    false
}

fn operation(line: &str, constants: u32) -> Option<[u32; 4]> {
    let (rhs, write) = line
        .strip_prefix("    { float4 _v = (float4)(")?
        .split_once(';')?;
    let (saturate, write) = match write.strip_prefix(" _v = saturate(_v);") {
        Some(rest) => (1, rest),
        None => (0, write),
    };
    let (index, mask) = write.strip_prefix(" r[")?.split_once("].")?;
    let index = index.parse::<u32>().ok().filter(|&i| i < 8)?;
    let (mask, output) = mask.split_once(" = _v.")?;
    if mask.is_empty() || output.strip_suffix("; }")? != mask {
        return None;
    }
    let mut lanes = 0;
    for byte in mask.bytes() {
        let lane = 1 << b"xyzw".iter().position(|&c| c == byte)?;
        if lane <= lanes {
            return None;
        }
        lanes |= lane;
    }
    let (rhs, double) = match rhs.strip_suffix(" * 2.0") {
        Some(rest) => (rest, 1),
        None => (rhs, 0),
    };
    let mut instruction = expression::lower(rhs.strip_suffix(')')?, constants)?;
    instruction[0] |= (index << 8) | (lanes << 12) | (saturate << 16) | (double << 17);
    Some(instruction)
}

pub(super) fn decode(source: &str) -> Option<Program> {
    let start = source.find("    { float4 _v = ")?;
    let constants = constant_count(&source[..start])?;
    let (body, tail) = source[start..].split_once("    PSOutput _out;\n")?;
    if !exports_color(tail) {
        return None;
    }
    let mut program = vec![[0, constants, 0, 0]];
    let mut color = false;
    for line in body.lines() {
        if program.len() > MAX_OPERATIONS {
            return None;
        }
        let op = operation(line, constants)?;
        color |= (op[0] >> 8) & 15 == 0;
        if op[0] & 255 == 23 {
            program[0][2] = 1;
        }
        program.push(op);
    }
    program[0][0] = (program.len() - 1) as u32;
    color.then(|| program.into_boxed_slice())
}

#[cfg(test)]
mod tests;
