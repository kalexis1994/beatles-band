use super::outline;
use input_prompts::symbols::{self, CELL_COUNT};
use std::{fmt::Write, fs, path::Path};

use crate::fragment_shader::SAMPLE;
const MAX_RECORDS: usize = 3900;

fn read_layers(name: &str, folder: Option<&Path>) -> Option<Vec<outline::Layer>> {
    if let Some(path) = folder.map(|dir| dir.join(format!("{name}.svg")))
        && path.is_file()
    {
        if fs::metadata(&path).is_ok_and(|info| info.len() <= 65536)
            && let Ok(source) = fs::read_to_string(&path)
            && let Some(layers) = outline::parse(&source)
            && layers.iter().map(|l| l.edges.len() + 2).sum::<usize>() <= 512
        {
            return Some(layers);
        }
        eprintln!("[glyphs] invalid or complex SVG {}", path.display());
    }
    if let Some(code) = name.strip_prefix("mapped-") {
        let glyph = crate::instrument_menu::glyph(code.parse().ok()?)?;
        return outline::parse(&glyph.svg());
    }
    outline::parse(&symbols::artwork(name)?.svg())
}

// The first records map font cells to a half-open range of paint layers.
// Each layer stores RGBA, edge count and fill rule, then its closed contours.
pub fn program(cells: [&str; CELL_COUNT], folder: Option<&Path>) -> Option<String> {
    let mut records = vec![[0.; 4]; CELL_COUNT];
    for (index, name) in cells.into_iter().enumerate() {
        // Virtual fret cells share the same face-button paths and overrides.
        if let Some(previous) = cells[..index].iter().position(|&other| other == name) {
            records[index] = records[previous];
            continue;
        }
        let start = records.len();
        for layer in read_layers(name, folder)? {
            records.push(layer.rgba);
            records.push([
                layer.edges.len() as f32,
                u8::from(layer.even_odd) as f32,
                0.,
                0.,
            ]);
            records.extend(layer.edges);
        }
        records[index] = [start as f32, records.len() as f32, 0., 0.];
    }
    if records.len() > MAX_RECORDS {
        return None;
    }
    let mut source = format!("static const float4 bandPaths[{}] = {{\n", records.len());
    for [a, b, c, d] in records {
        writeln!(source, "float4({a:.4},{b:.4},{c:.4},{d:.4}),").ok()?;
    }
    source.push_str("};\n");
    source.push_str(include_str!("glyph.hlsl"));
    Some(source)
}

pub fn replace_sample(original: &str, program: &str) -> Option<String> {
    if original.matches(SAMPLE).count() != 1 {
        return None;
    }
    Some(format!(
        "{program}\n{}",
        original.replace(SAMPLE, "bandGlyph(input.tc0.xy)")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use input_prompts::controls::Device;
    #[test]
    fn override_changes_only_the_requested_profile_and_invalid_svg_falls_back()
    -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("band-glyph-test-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let file = dir.join("key-RETURN.svg");
        let keyboard = program(symbols::bindings(Device::Keyboard), None).unwrap();
        let mouse = program(symbols::bindings(Device::Mouse), None).unwrap();
        fs::write(
            &file,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><path d="M10 8L24 8L24 36Z" fill="red"/></svg>"#,
        )?;
        assert!(program(symbols::bindings(Device::Keyboard), Some(&dir)).unwrap() != keyboard);
        assert!(program(symbols::bindings(Device::Mouse), Some(&dir)).unwrap() == mouse);
        fs::write(&file, "invalid")?;
        assert!(program(symbols::bindings(Device::Keyboard), Some(&dir)).unwrap() == keyboard);
        fs::remove_file(file)?;
        fs::remove_dir(dir)
    }

    #[test]
    fn each_profile_fits_the_shader_and_never_samples_a_bitmap() {
        for cells in [
            Device::Keyboard,
            Device::Mouse,
            Device::Xbox,
            Device::DualSense,
        ]
        .map(symbols::bindings)
        .into_iter()
        .chain([symbols::sdl_keyboard_bindings()])
        {
            let shader = program(cells, None).unwrap();
            let source = replace_sample(&format!("return {SAMPLE} * tint;"), &shader).unwrap();
            assert!(source.contains("bandGlyph(input.tc0.xy) * tint"));
            assert!(source.len() < 220 * 1024);
            assert!(!source.contains(".Sample("));
        }
        assert!(replace_sample("other shader", "").is_none());
    }
}
