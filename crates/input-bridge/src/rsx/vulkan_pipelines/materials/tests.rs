use super::*;

extern "C" fn unavailable(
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

#[allow(unsafe_code)]
pub(super) extern "C" fn translate(
    vertex: bool,
    control: u32,
    cube: u32,
    alpha: u32,
    code: *const u8,
    len: u32,
    out: *mut u8,
    size: u32,
) -> i32 {
    if len != 16 || size < 5 {
        return 0;
    }
    // SAFETY: Only the private fixture below invokes this callback, with
    // one 16-byte input and a writable buffer with at least five bytes.
    unsafe {
        let expected = if vertex { 3 } else { 0 };
        if *code != expected {
            return 0;
        }
        let stage = if vertex && control == 0 && cube == 0 && alpha == 0 {
            b"vert\0"
        } else if !vertex && control == 8 && cube == 16 && alpha == 516 {
            b"frag\0"
        } else {
            return 0;
        };
        std::ptr::copy_nonoverlapping(stage.as_ptr(), out, stage.len());
    }
    1
}

pub(super) fn material(bytes: &[u8]) -> Material<'_> {
    Material {
        family: "test",
        variation: 42,
        vertex: Program::Vertex(bytes),
        pixel: Program::Pixel {
            code: bytes,
            control: 8,
        },
    }
}

pub(super) fn fixture() -> Plan {
    let state = Parameters {
        alpha: [1, 516, 0, 8],
        fixed: [0; 31],
        attributes: 3,
        stride: 48,
        format: 3,
        targets: 1,
    };
    Plan {
        states: vec![state],
        draws: vec![Draw("test".into(), "000000000000002a".into(), 16, 0, 3)],
    }
}

#[test]
fn disc_plan_has_valid_unique_render_states_and_draws() {
    let plan = Plan::parse(PLAN).unwrap();
    let states: std::collections::HashSet<_> = plan.states.iter().collect();
    assert_eq!(states.len(), plan.states.len());
    let mut seen = std::collections::HashSet::new();
    for Draw(family, variation, cube, state, topology) in plan.draws {
        let p = plan.states[state];
        assert!((1..=16).contains(&p.attributes));
        assert_eq!(p.stride, p.attributes * 16);
        assert!(seen.insert((family, variation, cube, state, topology)));
    }
    assert!(Plan::parse(r#"{"states":[],"draws":[["test","000000000000002a",0,9,3]]}"#).is_err());
}

#[test]
fn cold_draw_reuses_exact_stages_and_keeps_unknown_states_live() {
    let code = std::array::from_fn::<_, 16, _>(|i| i as u8);
    let plan = fixture();
    let mut catalog = Catalog::default();
    let mut matches = plan.resolve([material(&code), material(&code)].into_iter(), translate);
    let (recipe, topology) = matches.pop().unwrap();
    assert_eq!((&*recipe.vertex, &*recipe.fragment), ("vert", "frag"));
    let expected = recipe.parameters;
    catalog.restore(recipe, topology);
    assert_eq!(catalog.prepare(|_, mask| if mask == 8 { 9 } else { 0 }), 1);
    let live = |parameters| Recipe {
        parameters,
        vertex: "vert".into(),
        fragment: "frag".into(),
    };
    let mut other = expected;
    other.fixed[0] = 1;
    assert_eq!(catalog.acquire(live(other), || 11), 11);
    assert_eq!(catalog.acquire(live(expected), || 12), 9);
    assert!(
        plan.resolve([material(&code)].into_iter(), unavailable)
            .is_empty()
    );
    assert!(
        plan.resolve([material(&code), material(&[1; 16])].into_iter(), translate)
            .is_empty()
    );
}

#[test]
fn index_invalidates_when_inputs_change_and_rejects_corruption() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let ark = root.join("part.ark");
    std::fs::write(&ark, [1])?;
    let open = |plan| index::Index::new(root, &disc::parts(root).unwrap(), plan).unwrap();
    let cache = open("one");
    let code = std::array::from_fn::<_, 16, _>(|i| i as u8);
    let recipes = fixture().resolve([material(&code)].into_iter(), translate);
    cache.save(&recipes)?;
    assert_eq!(cache.load(), Some(recipes));
    assert!(open("two").load().is_none());
    std::fs::write(&ark, [1, 2])?;
    assert!(open("one").load().is_none());
    let path = root.join("vulkan-materials-v1.index");
    let mut bytes = std::fs::read(&path)?;
    bytes[32] ^= 1;
    std::fs::write(&path, bytes)?;
    assert!(cache.load().is_none());
    std::fs::write(&path, [0; 8])?;
    assert!(cache.load().is_none());
    Ok(())
}
