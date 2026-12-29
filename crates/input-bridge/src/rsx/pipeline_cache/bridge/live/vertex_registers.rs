//! Avoid forcing the first-draw compiler to unroll 64 register initializers.
//! Only lower the SDK's exact declarations with statically known addresses.
use std::fmt::Write;

const INPUTS: &str = concat!(
    "    float4 v[16];\n",
    "    [unroll] for (int _k=0;_k<16;_k++) v[_k]=float4(0,0,0,1);\n",
);
const REGISTERS: &str = concat!(
    "    float4 r[32]; float4 o[16];\n",
    "    [unroll] for (int _i=0;_i<32;_i++) r[_i]=(float4)0;\n",
    "    [unroll] for (int _j=0;_j<16;_j++) o[_j]=float4(0,0,0,1);\n",
);

pub(super) fn lower(source: &str) -> Option<String> {
    if !source.is_ascii() || source.contains("band_vertex_") {
        return None;
    }
    let (prefix, rest) = source.split_once(INPUTS)?;
    let (inputs, code) = rest.split_once(REGISTERS)?;
    let mut declarations = String::from(prefix);
    let mut used = [0u32; 3];
    let mut rewritten = String::with_capacity(source.len());
    for body in [inputs, code] {
        let mut start = 0;
        let bytes = body.as_bytes();
        let identifier = |byte: &u8| byte.is_ascii_alphanumeric() || *byte == b'_';
        for (offset, name) in body.match_indices(['v', 'r', 'o']) {
            if (offset > 0 && identifier(&bytes[offset - 1]))
                || bytes.get(offset + 1).is_some_and(identifier)
            {
                continue;
            }
            let access = body[offset + 1..].strip_prefix('[')?;
            let (index, rest) = access.split_once(']')?;
            let number = index.parse::<u32>().ok()?;
            let (bank, limit, initial) = match name {
                "v" => (0, 16, "float4(0,0,0,1)"),
                "r" => (1, 32, "(float4)0"),
                "o" => (2, 16, "float4(0,0,0,1)"),
                _ => return None,
            };
            if number >= limit || index != number.to_string() {
                return None;
            }
            if used[bank] & (1 << number) == 0 {
                writeln!(
                    declarations,
                    "    float4 band_vertex_{name}{index} = {initial};"
                )
                .ok()?;
                used[bank] |= 1 << number;
            }
            rewritten.push_str(&body[start..offset]);
            write!(rewritten, "band_vertex_{name}{index}").ok()?;
            start = body.len() - rest.len();
        }
        rewritten.push_str(&body[start..]);
    }
    declarations.push_str(&rewritten);
    Some(declarations)
}

#[test]
fn defaults_and_static_bindings_survive_lowering() {
    let source = format!(
        "{INPUTS}    v[2]=input.a2;\n{REGISTERS}    r[31].xy=v[2].xy; o[1].xy=r[31].xy; return o[1];"
    );
    let result = lower(&source).unwrap();
    assert!(result.contains("band_vertex_o1 = float4(0,0,0,1);"));
    assert!(result.contains("band_vertex_r31 = (float4)0;"));
    assert!(result.contains("band_vertex_v2=input.a2;"));
    assert!(result.contains("band_vertex_o1.xy=band_vertex_r31.xy;"));
    assert!(!result.contains("unroll"));
    for indirect in ["r[32]", "r[addr]", "v[-1]", "o[16]", "v [0]"] {
        assert!(lower(&source.replace("r[31]", indirect)).is_none());
    }
}
