//! Offline profiling aid. Export only material IDs and fixed state after both
//! translated programs match a captured draw. Never serialize shader text.
use super::{Catalog, Draw, Material, PLAN, Plan, Translate, disc, package, translate_program};
use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    path::Path,
};

pub(super) fn export(
    path: &Path,
    catalog: &Catalog,
    root: &Path,
    parts: &[disc::Part],
    translate: Translate,
) -> io::Result<()> {
    if path.exists() {
        return Err(io::Error::other("Output exists"));
    }
    let archives = disc::scan(root, parts, |_| {})?;
    let materials = archives
        .iter()
        .filter_map(|bytes| package::parse(bytes))
        .flatten();
    let mut plan = Plan::parse(PLAN)?;
    let before = plan.draws.len();
    extend(&mut plan, catalog, materials, translate);
    let text = encode(&plan)?;
    Plan::parse(&text)?;
    fs::File::create_new(path)?.write_all(text.as_bytes())?;
    eprintln!(
        "[vk-materials] Exported {} observations ({} new)",
        plan.draws.len(),
        plan.draws.len() - before
    );
    Ok(())
}

fn extend<'a>(
    plan: &mut Plan,
    catalog: &Catalog,
    materials: impl Iterator<Item = Material<'a>>,
    translate: Translate,
) {
    let mut vertices = HashMap::new();
    for (recipe, variants) in &catalog.recipes {
        vertices
            .entry(recipe.vertex.as_bytes())
            .or_insert_with(Vec::new)
            .push((recipe, variants.mask));
    }
    let mut output = vec![0; super::MAX_SHADER];
    let mut pixels = vec![0; super::MAX_SHADER];
    let mut discovered = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for material in materials {
        let Some((vertex, _)) = translate_program(material.vertex, translate, &mut output, 0, 0)
        else {
            continue;
        };
        let Some(draws) = vertices.get(vertex) else {
            continue;
        };
        for &(recipe, mask) in draws {
            if seen.contains(recipe) {
                continue;
            }
            let p = recipe.parameters;
            let alpha = if p.alpha[0] != 0 { p.alpha[1] } else { 0 };
            let Some(cube) = [0, 16].into_iter().find(|&cube| {
                translate_program(material.pixel, translate, &mut pixels, cube, alpha)
                    .is_some_and(|(fragment, _)| fragment == recipe.fragment.as_bytes())
            }) else {
                continue;
            };
            seen.insert(recipe);
            for topology in 0..super::TOPOLOGIES {
                if mask & (1 << topology) != 0 {
                    discovered.push((material.family, material.variation, cube, p, topology));
                }
            }
        }
    }
    discovered.sort();
    for (family, id, cube, parameters, topology) in discovered {
        let state = plan
            .states
            .iter()
            .position(|s| s == &parameters)
            .unwrap_or_else(|| {
                plan.states.push(parameters);
                plan.states.len() - 1
            });
        let draw = Draw(family.into(), format!("{id:016x}"), cube, state, topology);
        if !plan.draws.contains(&draw) {
            plan.draws.push(draw);
        }
    }
    plan.draws.sort();
}

fn encode(plan: &Plan) -> io::Result<String> {
    fn rows(values: &[impl serde::Serialize]) -> Result<String, serde_json::Error> {
        Ok(values
            .iter()
            .map(serde_json::to_string)
            .collect::<Result<Vec<_>, _>>()?
            .join(",\n    "))
    }
    Ok(format!(
        "{{\n  \"states\": [\n    {}\n  ],\n  \"draws\": [\n    {}\n  ]\n}}\n",
        rows(&plan.states)?,
        rows(&plan.draws)?
    ))
}

#[test]
fn unmatched_sources_stay_private_and_exact_matches_round_trip() {
    let bytes = std::array::from_fn::<_, 16, _>(|i| i as u8);
    let mut plan = super::tests::fixture();
    plan.draws.clear();
    let mut catalog = Catalog::default();
    let recipe = |fragment: &str| super::Recipe {
        parameters: plan.states[0],
        vertex: "vert".into(),
        fragment: fragment.into(),
    };
    catalog.restore(recipe("frag"), 3);
    catalog.restore(recipe("unmatched"), 4);
    let translate = super::tests::translate;
    let materials = || [super::tests::material(&bytes)].into_iter();
    extend(&mut plan, &catalog, materials(), translate);
    let text = encode(&plan).unwrap();
    assert!(!text.contains("unmatched") && !text.contains("frag"));
    assert_eq!(
        Plan::parse(&text)
            .unwrap()
            .resolve(materials(), translate)
            .len(),
        1
    );
}
