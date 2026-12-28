use super::*;

fn recipe() -> Recipe {
    Recipe {
        parameters: Parameters {
            alpha: [0; 4],
            fixed: [0; 31],
            attributes: 2,
            stride: 32,
            format: 3,
            targets: 1,
        },
        vertex: "vertex".into(),
        fragment: "fragment".into(),
    }
}

#[test]
fn one_prepared_handle_for_multiple_topologies_and_one_owner() {
    let mut catalog = Catalog::default();
    for topology in [3, 4, 3] {
        catalog.restore(recipe(), topology);
    }
    assert_eq!(
        catalog.prepare(|_, mask| {
            assert_eq!(mask, 0b11000);
            7
        }),
        1
    );
    let mut other = recipe();
    other.parameters.fixed[0] = 1;
    assert_eq!(catalog.acquire(other, || 4), 4);
    assert_eq!(catalog.acquire(recipe(), || 5), 7);
    assert_eq!(catalog.acquire(recipe(), || 6), 6);
    catalog.record(7, 3, |_, _| panic!("already persisted"));
}

#[test]
fn failed_preparation_retries_live_and_reused_slots_track_the_new_owner() {
    let mut catalog = Catalog::default();
    catalog.restore(recipe(), 3);
    assert_eq!(catalog.prepare(|_, _| 0), 0);
    assert_eq!(catalog.acquire(recipe(), || 1), 1);
    let mut other = recipe();
    other.fragment.push('2');
    catalog.acquire(other, || 1);
    catalog.record(1, 3, |_, _| false);
    let mut saved = None;
    catalog.record(1, 3, |recipe, index| {
        saved = Some((recipe.fragment.clone(), index));
        true
    });
    assert_eq!(saved, Some(("fragment2".into(), 3)));
    catalog.record(1, 3, |_, _| panic!("duplicate"));
}

#[test]
fn invalid_inputs_cannot_reach_preparation() {
    assert_eq!(size_of::<Parameters>(), 39 * size_of::<u32>());
    let mut catalog = Catalog::default();
    for invalid in [0, 4, 13, u32::MAX] {
        let mut bad = recipe();
        bad.parameters.format = invalid;
        catalog.restore(bad, 0);
    }
    let mut bad = recipe();
    bad.parameters.attributes = 17;
    catalog.restore(bad, 3);
    let mut bad = recipe();
    bad.fragment.push('\0');
    catalog.restore(bad, 3);
    catalog.restore(recipe(), u32::MAX);
    assert_eq!(catalog.prepare(|_, _| panic!("invalid recipe")), 0);
}

#[test]
fn cache_round_trip_ignores_incomplete_or_changed_files() {
    let root = std::env::temp_dir().join(format!("band-vk-test-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let mut session = storage::open(&root).unwrap();
    session.catalog.acquire(recipe(), || 1);
    session
        .catalog
        .record(1, 3, |key, topology| session.writer.queue((key, topology)));
    drop(session);
    let mut restored = storage::open(&root).unwrap();
    assert_eq!(
        restored.catalog.prepare(|_, mask| {
            assert_eq!(mask, 8);
            1
        }),
        1
    );
    drop(restored);
    let directory = root.join("vulkan-pipelines-v1");
    let path = std::fs::read_dir(&directory)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    std::fs::copy(&path, directory.join("pending.part")).unwrap();
    std::fs::write(path, b"[]").unwrap();
    assert!(storage::open(&root).unwrap().catalog.recipes.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn budget_limits_only_affect_preparation() {
    let mut catalog = Catalog::default();
    for index in 0..MAX_RECIPES {
        let mut next = recipe();
        next.vertex.push_str(&index.to_string());
        catalog.restore(next, 3);
    }
    assert_eq!(catalog.recipes.len(), MAX_RECIPES);
    assert_eq!(catalog.acquire(recipe(), || 2), 2);
    catalog.record(2, 3, |_, _| panic!("over budget"));
    let mut existing = recipe();
    existing.vertex.push('0');
    catalog.restore(existing, 4);
    assert_eq!(catalog.recipes.values().filter(|r| r.mask == 24).count(), 1);
}
