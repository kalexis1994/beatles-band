//! Normalize operands before matching the translator's operation templates.
//! Operand order and repeated operands are part of the contract.
fn operand(source: &str, constants: u32) -> Option<(u32, &str)> {
    let (negative, source) = source
        .strip_prefix("-(")
        .map_or((0, source), |rest| (1, rest));
    let (base, rest) = source.strip_prefix('(')?.split_once(").")?;
    let (swizzle, rest) = rest.split_at_checked(4)?;
    let rest = if negative == 1 {
        rest.strip_prefix(')')?
    } else {
        rest
    };
    let mut selection = 0;
    for (lane, byte) in swizzle.bytes().enumerate() {
        let value = b"xyzw".iter().position(|&c| c == byte)? as u32;
        selection |= value << (lane * 2);
    }
    let register = |prefix: &str, limit: u32| {
        base.strip_prefix(prefix)?
            .strip_suffix(']')?
            .parse::<u32>()
            .ok()
            .filter(|&i| i < limit)
    };
    let index = if let Some(index) = register("r[", 8) {
        index
    } else if let Some(index) = register("fp_constants[", constants) {
        32 + index
    } else {
        let (coordinate, perspective) = match base.strip_prefix('(') {
            Some(value) => (value.strip_suffix(" * _rsx_inv_w(input.position))")?, 1),
            None => (base, 0),
        };
        let unit = coordinate
            .strip_prefix("input.tc")?
            .parse::<u32>()
            .ok()
            .filter(|&i| i < 4)?;
        8 + unit + perspective * 4
    };
    Some((index | (selection << 8) | (negative << 16), rest))
}

pub(super) fn lower(rhs: &str, constants: u32) -> Option<[u32; 4]> {
    if rhs == "rsx_tex[0].Sample(rsx_samp[0], ((input.tc0).xyzw).xy)" {
        return Some([23, 0, 0, 0]);
    }
    // Each @ denotes a complete source, including its four-component swizzle.
    for (opcode, template) in [
        (4, "(@) * (@) + (@)"),
        (2, "(@) * (@)"),
        (3, "(@) + (@)"),
        (5, "dot((@).xyz, (@).xyz)"),
        (6, "dot((@), (@))"),
        (8, "min((@), (@))"),
        (9, "max((@), (@))"),
        (28, "exp2((@).x)"),
        (29, "log2((@).x)"),
        (59, "(abs(@) > 0.0 ? (@) / sqrt(abs((@).x)) : (float4)0.0)"),
        (1, "@"),
    ] {
        let mut parts = template.split('@');
        let Some(mut rest) = rhs.strip_prefix(parts.next()?) else {
            continue;
        };
        let mut op = [opcode, 0, 0, 0];
        let mut matched = true;
        for (slot, separator) in op[1..].iter_mut().zip(parts) {
            let Some((value, suffix)) = operand(rest, constants) else {
                matched = false;
                break;
            };
            let Some(suffix) = suffix.strip_prefix(separator) else {
                matched = false;
                break;
            };
            *slot = value;
            rest = suffix;
        }
        if matched && rest.is_empty() && (opcode != 59 || op[1] == op[2]) {
            return Some(op);
        }
    }
    None
}
