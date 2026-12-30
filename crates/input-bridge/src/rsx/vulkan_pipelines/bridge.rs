//! Single-producer API. The backend owns the opaque session from engine
//! initialization until shutdown. Preparation never calls back into a live
//! session. A zero mask creates modules only, before the first draw.
use super::{Parameters, Recipe, Session, materials, storage};
use crate::rsx::disc_materials::Translate;
use std::{
    ffi::{CStr, CString, c_char},
    path::Path,
    ptr,
    time::Instant,
};

type Create = unsafe extern "C" fn(*const Parameters, *const c_char, *const c_char, u32) -> u32;

#[unsafe(no_mangle)]
unsafe extern "C" fn band_vk_open_recipes(create: Create, translate: Translate) -> *mut Session {
    let Some(root) = std::env::var_os("PS3RECOMP_SPIRV_CACHE").filter(|s| !s.is_empty()) else {
        return ptr::null_mut();
    };
    let started = Instant::now();
    let mut session = match storage::open(Path::new(&root)) {
        Ok(session) => session,
        Err(error) => {
            eprintln!("[vk-recipes] Cannot open cache: {error}");
            return ptr::null_mut();
        }
    };
    if let Some(disc) = std::env::var_os("PS3_VFS_ROOT")
        && std::env::var_os("BAND_NO_DISC_SHADERS").is_none()
        && let Err(error) = materials::prepare(
            &mut session.catalog,
            Path::new(&disc),
            Path::new(&root),
            translate,
        )
    {
        eprintln!("[vk-materials] Disc preparation unavailable: {error}");
    }
    let count = session.catalog.prepare(|recipe, mask| {
        let (Ok(vertex), Ok(fragment)) = (
            CString::new(recipe.vertex.as_str()),
            CString::new(recipe.fragment.as_str()),
        ) else {
            return 0;
        };
        // SAFETY: The backend consumes the strings and state synchronously.
        unsafe { create(&recipe.parameters, vertex.as_ptr(), fragment.as_ptr(), mask) }
    });
    eprintln!(
        "[vk-recipes] Prepared {count} pipelines from {} recipes in {} ms",
        session.catalog.recipes.len(),
        started.elapsed().as_millis()
    );
    Box::into_raw(Box::new(session))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn band_vk_acquire_pipeline(
    session: *mut Session,
    parameters: *const Parameters,
    vertex: *const c_char,
    fragment: *const c_char,
    create: Create,
) -> u32 {
    // SAFETY: The engine serializes all calls and provides two terminated
    // HLSL strings and an aligned parameters object for the entire call.
    let (Some(session), Some(parameters)) = (unsafe { (session.as_mut(), parameters.as_ref()) })
    else {
        return 0;
    };
    if vertex.is_null() || fragment.is_null() {
        return 0;
    }
    // SAFETY: A zero mask never invokes the variant observer.
    let compile = || unsafe { create(parameters, vertex, fragment, 0) };
    // SAFETY: Both strings remain owned by the draw engine until return.
    let (Ok(vs), Ok(fs)) = (unsafe {
        (
            CStr::from_ptr(vertex).to_str(),
            CStr::from_ptr(fragment).to_str(),
        )
    }) else {
        let handle = compile();
        session.catalog.active.remove(&handle);
        return handle;
    };
    let mut state = *parameters;
    // Alpha reference is a per-draw constant, never baked into a Vulkan variant.
    state.alpha[2] = 0;
    session.catalog.acquire(
        Recipe {
            parameters: state,
            vertex: vs.into(),
            fragment: fs.into(),
        },
        compile,
    )
}

#[unsafe(no_mangle)]
unsafe extern "C" fn band_vk_record_variant(session: *mut Session, handle: u32, topology: u32) {
    // SAFETY: Called on the renderer thread only, outside preparation.
    if let Some(session) = unsafe { session.as_mut() } {
        session.catalog.record(handle, topology, |recipe, index| {
            session.writer.queue((recipe, index))
        });
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn band_vk_close_recipes(session: *mut Session) {
    if !session.is_null() {
        // SAFETY: The renderer returns the original Box once and clears its pointer.
        drop(unsafe { Box::from_raw(session) });
    }
}
