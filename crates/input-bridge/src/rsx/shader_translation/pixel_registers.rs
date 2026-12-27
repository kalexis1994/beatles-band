//! FXC expands the loop over both 48-register banks before removing unused
//! assignments. Give each statically addressed register one local.
//! Keep the original HLSL for shader identity, diagnostics and fallback.

use std::fmt::Write;

// Match only the exact register declarations and defaults emitted by the SDK.
pub(super) const REGISTER_SETUP: &str = concat!(
    "    float4 r[48]; float4 h[48];\n",
    "    [unroll] for (int _i = 0; _i < 48; _i++) { r[_i] = (float4)0; h[_i] = (float4)0; }\n",
);

fn identifier(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

pub(super) fn specialize(source: &str) -> Option<String> {
    if !source.is_ascii() || source.contains("band_reg_") || source.contains('\0') {
        return None;
    }
    let (prefix, body) = source.split_once(REGISTER_SETUP)?;
    let mut output = String::with_capacity(source.len());
    output.push_str(prefix);
    let mut rewritten = String::with_capacity(body.len());
    let mut copied = 0;
    let mut used = [0u64; 2];
    for (offset, bank) in body.match_indices(['r', 'h']) {
        let bytes = body.as_bytes();
        if (offset > 0 && identifier(bytes[offset - 1]))
            || bytes.get(offset + 1).is_some_and(|&b| identifier(b))
        {
            continue;
        }

        // Any indirect, noncanonical or out-of-bounds access requires the
        // original arrays. Never partially specialize a shader.
        let access = body[offset + 1..].strip_prefix('[')?;
        let (index, rest) = access.split_once(']')?;
        let number = index.parse::<u32>().ok()?;
        if number >= 48 || index != number.to_string() {
            return None;
        }
        let registers = &mut used[usize::from(bank == "h")];
        let bit = 1u64 << number;
        if *registers & bit == 0 {
            *registers |= bit;
            // A partial write must leave every other lane at zero.
            writeln!(output, "    float4 band_reg_{bank}{index} = (float4)0;").ok()?;
        }
        rewritten.push_str(body.get(copied..offset)?);
        write!(rewritten, "band_reg_{bank}{index}").ok()?;
        copied = body.len() - rest.len();
    }
    output.push_str(&rewritten);
    output.push_str(&body[copied..]);
    Some(output)
}
