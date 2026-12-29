//! Translate on the renderer thread. Only independent compiler calls can run
//! concurrently. Predicted variants never select live bindings.
mod coverage;
use super::{
    super::{MAX_SHADER_BYTES, composites::reduced, venues},
    package::{MAX_VARIANTS, Material, Program},
};
use std::{
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::Duration,
};

pub(crate) type Translate = extern "C" fn(bool, u32, u32, u32, *const u8, u32, *mut u8, u32) -> i32;
pub(crate) type Compile = extern "C" fn(bool, bool, *const u8, u32, &mut u64) -> i32;

struct Source {
    text: Vec<u8>,
    vertex: bool,
    indexed: bool,
    // Generated output adaptations are compiler jobs, not single-target venue passes.
    translated_material: bool,
}

#[derive(Default)]
pub(super) struct Stages {
    pub effects: super::SceneEffects,
    sources: Vec<Source>,
    jobs: Vec<(usize, bool)>,
    pub rejected: usize,
    pub variants: usize,
    pub families: usize,
}

impl Stages {
    pub fn translate<'a>(
        materials: impl Iterator<Item = Material<'a>>,
        translate: Translate,
        motion_supported: bool,
        mut progress: impl FnMut(usize),
    ) -> Self {
        let mut stages = Self::default();
        let mut programs = HashMap::new();
        let mut jobs = HashSet::new();
        let mut identities = HashSet::new();
        let mut families = HashSet::new();
        let mut buffer = vec![0; MAX_SHADER_BYTES];
        let mut budget = 384 * 1024 * 1024;
        // A program shared by different materials may need an alpha-test
        // variant even if its first use only draws solid surfaces.
        let materials: Vec<_> = materials.take(MAX_VARIANTS + 1).collect();
        let material_cutouts: HashSet<_> = materials
            .iter()
            .filter(|m| venues::needs_material_cutout(m.family, m.variation))
            .map(|m| m.pixel)
            .collect();
        for (index, material) in materials.into_iter().enumerate() {
            if index >= MAX_VARIANTS {
                stages.rejected += 1;
                break;
            }
            families.insert(material.family);
            identities.insert((material.family, material.variation));
            let mut dxil = false;
            let mut vertex_id = None;
            for program in [material.vertex, material.pixel] {
                let range = programs.entry(program).or_insert_with(|| {
                    let start = stages.sources.len();
                    let base = source(program, translate, &mut buffer, 0, 0)?;
                    let extras = variants(
                        &base,
                        program,
                        translate,
                        &mut buffer,
                        material_cutouts.contains(&program),
                    );
                    let bytes =
                        base.text.len() + extras.iter().map(|s| s.text.len()).sum::<usize>();
                    budget = usize::checked_sub(budget, bytes)?;
                    stages.sources.push(base);
                    stages.sources.extend(extras);
                    Some(start..stages.sources.len())
                });
                let Some(ids) = range else {
                    stages.rejected += 1;
                    continue;
                };
                if stages.sources[ids.start].vertex {
                    vertex_id = Some(ids.start);
                } else if let Some(vertex) = vertex_id {
                    if matches!(
                        material.family,
                        "standard"
                            | "multimesh"
                            | "postprocess"
                            | "blur"
                            | "particles"
                            | "downsample"
                            | "depthvolume"
                            | "unwrapuv"
                            | "fur"
                    ) {
                        for id in ids.clone() {
                            if !stages.sources[id].translated_material {
                                continue;
                            }
                            stages.effects.venues.observe(
                                material.family,
                                material.variation,
                                &stages.sources[vertex].text,
                                &stages.sources[id].text,
                            );
                        }
                    }
                    if material.family == "postprocess" {
                        stages.effects.intermediate.observe(
                            material.variation,
                            &stages.sources[vertex].text,
                            &stages.sources[ids.start].text,
                        );
                    }
                    stages.effects.observe(
                        &stages.sources[vertex].text,
                        &stages.sources[ids.start].text,
                    );
                }
                for id in ids.clone() {
                    if stages.sources[id].vertex {
                        dxil = stages.sources[id].indexed;
                    }
                    if jobs.insert((id, dxil)) {
                        stages.jobs.push((id, dxil));
                    }
                }
            }
            progress(index + 1);
        }
        stages.variants = identities.len();
        stages.families = families.len();
        stages.queue_coverage_stages(&mut budget);
        if motion_supported {
            stages.queue_motion_stages(budget);
        }
        stages
    }

    /// Compile the extra shader stages with the disc worker pool. Creating
    /// device pipelines later stays on the render thread and uses the active mode.
    fn queue_motion_stages(&mut self, mut budget: usize) {
        let indexed: HashSet<_> = self
            .sources
            .iter()
            .filter(|source| source.vertex && source.indexed)
            .map(|source| source.text.as_slice())
            .collect();
        let mut unique = HashSet::new();
        for (vertex, pixel) in self.effects.venues.opaque_programs() {
            let dxil = indexed.contains(vertex.as_bytes());
            let Some((vs, ps)) = crate::rsx::motion::shader_pair(vertex, pixel) else {
                continue;
            };
            if vs.len() >= MAX_SHADER_BYTES || ps.len() >= MAX_SHADER_BYTES {
                continue;
            }
            for (vertex, text) in [(true, vs), (false, ps)] {
                let length = text.len();
                if length <= budget && unique.insert((vertex, dxil, text)) {
                    budget -= length;
                }
            }
        }
        for (vertex, dxil, text) in unique {
            self.enqueue(vertex, dxil, text.into_bytes());
        }
    }

    pub(super) fn enqueue(&mut self, vertex: bool, dxil: bool, text: Vec<u8>) {
        self.jobs.push((self.sources.len(), dxil));
        self.sources.push(Source {
            text,
            vertex,
            indexed: vertex && dxil,
            translated_material: false,
        });
    }

    pub(super) fn job_count(&self) -> usize {
        self.jobs.len()
    }

    pub fn compile(&self, compile: Compile, mut progress: impl FnMut(usize, usize)) -> Results {
        let count = self.jobs.len();
        let workers = thread::available_parallelism()
            .map_or(1, usize::from)
            .clamp(1, 8);
        let next = AtomicUsize::new(0);
        let complete = AtomicUsize::new(0);
        let mut results = Results::default();
        let run = || {
            let mut results = Results::default();
            while let Some(&(id, dxil)) = self.jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                let source = &self.sources[id];
                let mut hash = 0;
                let length = source.text.len() as u32;
                let status = compile(source.vertex, dxil, source.text.as_ptr(), length, &mut hash);
                match status {
                    1 | 2 => {
                        let tag = if source.vertex { 'V' } else { 'P' };
                        results
                            .files
                            .insert(format!("{tag}_{hash:016X}_{length:08X}.bin"));
                        results.compiled += usize::from(status == 2);
                    }
                    _ => results.failed += 1,
                }
                complete.fetch_add(1, Ordering::Relaxed);
            }
            results
        };
        thread::scope(|scope| {
            let handles: Vec<_> = (0..workers.min(count))
                .filter_map(|_| {
                    thread::Builder::new()
                        .name("material-compiler".into())
                        .spawn_scoped(scope, run)
                        .ok()
                })
                .collect();
            if handles.is_empty() {
                results = run();
            }
            while handles.iter().any(|handle| !handle.is_finished()) {
                progress(complete.load(Ordering::Relaxed), count);
                thread::sleep(Duration::from_millis(30));
            }
            for handle in handles {
                if let Ok(batch) = handle.join() {
                    results.files.extend(batch.files);
                    results.compiled += batch.compiled;
                    results.failed += batch.failed;
                } else {
                    results.failed += 1;
                }
            }
        });
        results
    }
}

#[derive(Default)]
pub(super) struct Results {
    pub files: HashSet<String>,
    pub compiled: usize,
    pub failed: usize,
}

fn source(
    program: Program<'_>,
    translate: Translate,
    output: &mut [u8],
    cube_mask: u32,
    alpha_func: u32,
) -> Option<Source> {
    let mut native;
    let (vertex, control, code) = match program {
        Program::Vertex(bytes) => {
            native = bytes.to_vec();
            // Vertex words reach the renderer through the command processor.
            for word in native.as_chunks_mut::<4>().0 {
                word.reverse();
            }
            (true, 0, native.as_slice())
        }
        Program::Pixel { code, control } => (false, u32::from(control), code),
    };
    output[0] = 0;
    let status = translate(
        vertex,
        control,
        cube_mask,
        alpha_func,
        code.as_ptr(),
        code.len() as u32,
        output.as_mut_ptr(),
        output.len() as u32,
    );
    if !matches!(status, 1 | 2) {
        return None;
    }
    let length = memchr::memchr(0, output)?;
    (length > 0).then(|| Source {
        text: output[..length].to_vec(),
        vertex,
        indexed: status == 2,
        translated_material: true,
    })
}

// Extra permutations never choose the runtime binding. Each is keyed by
// its full source so unused variants cannot alter a live draw.
fn variants(
    base: &Source,
    program: Program<'_>,
    translate: Translate,
    buffer: &mut [u8],
    material_cutout: bool,
) -> Vec<Source> {
    use crate::rsx::{hdr, packed_depth};
    let mut extra = Vec::new();
    if base.vertex {
        return extra;
    }
    let Ok(text) = std::str::from_utf8(&base.text) else {
        return extra;
    };
    if let Some(depth) = packed_depth::adapt_depth_samples(text) {
        // Mirror the live path: depth binding, optional light target, then
        // scene filtering. Both output modes can be used in one session.
        if let Some(lighting) = hdr::lighting_outputs(&depth) {
            add_composite(&mut extra, lighting, 2);
        }
        add_composite(&mut extra, depth, 0);
        if reduced::needs_native_sample(venues::sampled_units(text))
            && let Some(lighting) = hdr::lighting_outputs(text)
        {
            add_composite(&mut extra, lighting, 2);
        }
    } else if text.contains("rsx_tex[6].Sample")
        && (text.contains("rsx_tex[7].Sample") || reduced::color_only(venues::sampled_units(text)))
    {
        if let Some(lighting) = hdr::lighting_outputs(text) {
            add_composite(&mut extra, lighting, 2);
        }
        if let Some(filtered) = crate::rsx::scene_filter::for_target(text, 0) {
            add_pixel_variant(&mut extra, filtered);
        }
    }
    // Environment maps use texture unit 4. Keep the original 2D variant too.
    if text.contains("rsx_tex[4].Sample")
        && let Some(cube) = source(program, translate, buffer, 1 << 4, 0)
    {
        extra.push(cube);
    }
    // The common cutout pass compares against the buffered alpha reference
    // with GL_GREATER. Lit cutouts also read both lighting samplers.
    const GREATER: u32 = 0x0204;
    if (coverage::needs_cutout(text)
        || venues::needs_lit_cutout(text)
        || (material_cutout && matches!(venues::sampled_units(text), 0 | 7 | 0x1001)))
        && let Some(alpha) = source(program, translate, buffer, 0, GREATER)
    {
        extra.push(alpha);
    }
    extra
}

fn add_composite(extra: &mut Vec<Source>, source: String, target: u32) {
    let filtered = crate::rsx::scene_filter::for_target(&source, target).unwrap_or(source);
    add_pixel_variant(extra, filtered);
}

fn add_pixel_variant(extra: &mut Vec<Source>, source: String) {
    if source.len() < MAX_SHADER_BYTES {
        extra.push(Source {
            text: source.into_bytes(),
            vertex: false,
            indexed: false,
            translated_material: false,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "C" fn unused(
        _: bool,
        _: u32,
        _: u32,
        _: u32,
        _: *const u8,
        _: u32,
        _: *mut u8,
        _: u32,
    ) -> i32 {
        0
    }

    #[test]
    fn worker_queue_shares_motion_stages_and_respects_source_budget() {
        let vertex = "struct VSOutput {}; float4 vp_c[512];    float4 vp_posoffset;
            float4 a0:ATTR0; float4 a2:ATTR2; float4 a8:ATTR8;
            VSOutput main(VSInput input) { Out.pos = float4(0);    return Out;}";
        let mut stages = Stages::default();
        for value in [0, 1] {
            let pixel = format!(
                "struct PSInput {{}}; float4 main(PSInput input) : SV_TARGET {{ return {value}; }}"
            );
            stages.effects.venues.observe(
                "standard",
                0x0060_0000,
                vertex.as_bytes(),
                pixel.as_bytes(),
            );
        }
        stages.queue_motion_stages(0);
        assert!(stages.jobs.is_empty());
        stages.queue_motion_stages(65536);
        assert_eq!(stages.jobs.len(), 3);
        assert_eq!(
            stages.sources.iter().filter(|source| source.vertex).count(),
            1
        );
    }

    #[test]
    fn sharp_scene_variants_match_both_live_output_modes() {
        use crate::rsx::{hdr, scene_filter};
        let mut shader = String::from(
            "float4 fp_alpha;\nfloat4 position : SV_POSITION;\nfloat4 t1 : SV_TARGET1;\nPSOutput main(PSInput input) {\n",
        );
        for unit in [6, 7, 11] {
            shader.push_str(&format!(
                "    rsx_tex[{unit}].Sample(rsx_samp[{unit}], ((input.tc0).xyzw).xy);\n"
            ));
        }
        shader.push_str("    PSOutput _out;\n    _out.t0 = (_o0 == _o0) ? _o0 : (float4)0;\n    return _out;\n}");
        let base = Source {
            text: shader.as_bytes().to_vec(),
            vertex: false,
            indexed: false,
            translated_material: true,
        };
        let program = Program::Pixel {
            code: &[0; 16],
            control: 0x8440,
        };
        let extra = variants(&base, program, unused, &mut [], false);
        assert_eq!(extra.len(), 2);
        assert!(extra.iter().all(|stage| !stage.translated_material));
        for (target, output) in [(2, hdr::lighting_outputs(&shader).unwrap()), (0, shader)] {
            let expected = scene_filter::for_target(&output, target).unwrap();
            assert!(expected.contains("band_base_rgb"));
            assert!(extra.iter().any(|stage| stage.text == expected.as_bytes()));
        }
    }

    #[test]
    fn auxiliary_focus_prepares_both_native_and_packed_hdr_bytecode() {
        use crate::rsx::{hdr, packed_depth, scene_filter};
        let mut shader = String::from("float4 t1 : SV_TARGET1;\nPSOutput main(PSInput input) {\n");
        for unit in [6, 7, 8, 9, 11, 13] {
            shader.push_str(&format!("    {{ float4 _v = rsx_tex[{unit}].Sample(rsx_samp[{unit}], uv); r[0].xyz = _v.xyz; }}\n"));
        }
        shader.push_str("    floor(dot(a, b));\n    PSOutput _out;\n    return _out;\n}");
        let base = Source {
            text: shader.as_bytes().to_vec(),
            vertex: false,
            indexed: false,
            translated_material: true,
        };
        let program = Program::Pixel {
            code: &[0; 16],
            control: 0x8440,
        };
        let extra = variants(&base, program, unused, &mut [], false);
        assert_eq!(extra.len(), 3);
        for source in [packed_depth::adapt_depth_samples(&shader).unwrap(), shader] {
            let hdr = hdr::lighting_outputs(&source).unwrap();
            let expected = scene_filter::for_target(&hdr, 2).unwrap_or(hdr);
            assert!(extra.iter().any(|s| s.text == expected.as_bytes()));
        }
    }

    #[test]
    fn prepares_the_companion_light_target_without_changing_the_sdr_shader() {
        let shader = "float4 t1 : SV_TARGET1;\nPSOutput main(PSInput input) {\n    rsx_tex[6].Sample(uv); rsx_tex[7].Sample(uv);\n    PSOutput _out;\n    return _out;\n}";
        let base = Source {
            text: shader.as_bytes().to_vec(),
            vertex: false,
            indexed: false,
            translated_material: true,
        };
        let program = Program::Pixel {
            code: &[0; 16],
            control: 0x8440,
        };
        let extra = variants(&base, program, unused, &mut [0; 2], false);
        assert_eq!(extra.len(), 1);
        assert_eq!(
            extra[0].text,
            crate::rsx::hdr::lighting_outputs(shader)
                .unwrap()
                .as_bytes()
        );
        assert_eq!(base.text, shader.as_bytes());
    }

    #[test]
    fn optional_variants_preserve_the_base_and_require_relevant_reads() {
        #[allow(unsafe_code)]
        extern "C" fn translate_variant(
            _: bool,
            _: u32,
            cube: u32,
            alpha: u32,
            _: *const u8,
            _: u32,
            out: *mut u8,
            capacity: u32,
        ) -> i32 {
            let value = match (cube, alpha) {
                (16, 0) => b'C',
                (0, 516) => b'A',
                _ => return 0,
            };
            if capacity < 2 {
                return 0;
            }
            // SAFETY: the synthetic test supplies two writable output bytes.
            unsafe {
                out.write(value);
                out.add(1).write(0);
            }
            1
        }
        let program = Program::Pixel {
            code: &[0; 16],
            control: 0x8440,
        };
        let mut buffer = [0; 2];
        for (shader, expected) in [
            ("rsx_tex[0].Sample(uv)", Some(b'A')),
            ("rsx_tex[4].Sample(uv)", Some(b'C')),
            ("rsx_tex[0].Sample(uv); rsx_tex[4].Sample(uv)", Some(b'C')),
            ("rsx_tex[0].Sample(uv); rsx_tex[3].Sample(uv)", None),
            (
                "rsx_tex[0].Sample(uv); rsx_tex[1].Sample(uv); rsx_tex[2].Sample(uv)",
                None,
            ),
            (
                "rsx_tex[0].Sample(uv); rsx_tex[7].Sample(uv); rsx_tex[10].Sample(uv)",
                Some(b'A'),
            ),
            ("rsx_tex[7].Sample(uv); rsx_tex[10].Sample(uv)", None),
            ("Texture2D rsx_tex[16];", None),
        ] {
            let base = Source {
                text: shader.as_bytes().to_vec(),
                vertex: false,
                indexed: false,
                translated_material: true,
            };
            let extras = variants(&base, program, translate_variant, &mut buffer, false);
            if shader == "Texture2D rsx_tex[16];" || shader.contains("rsx_tex[2].Sample") {
                let cutout = variants(&base, program, translate_variant, &mut buffer, true);
                assert_eq!(cutout[0].text, b"A");
            }
            assert_eq!(extras.len(), usize::from(expected.is_some()));
            assert_eq!(extras.first().map(|s| s.text[0]), expected);
            assert_eq!(base.text, shader.as_bytes());
        }
    }
}
