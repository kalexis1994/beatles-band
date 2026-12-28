//! All calls are synchronous on the Live Draw render thread.
use super::viewport::SceneViewport;
use super::{Bank, Geometry, History, shader};

/// # Safety
/// The caller passes a writable D3D12 scissor RECT for this draw.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_scale_scissor(viewport: SceneViewport, bounds: *mut [i32; 4]) {
    // SAFETY: the C adapter lends the four LONG values exclusively for this call.
    if let Some(rect) = unsafe { bounds.as_mut() } {
        *rect = viewport.scale_scissor(*rect);
    }
}

/// # Safety
/// The renderer lends a completed RG16F readback mapped for pitch * height bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_report_motion(
    mapped: *const u16,
    width: u32,
    height: u32,
    pitch: u32,
) {
    if mapped.is_null()
        || !mapped.is_aligned()
        || width == 0
        || height == 0
        || width > 8192
        || height > 8192
        || pitch < width * 4
        || pitch > 32768
        || !pitch.is_multiple_of(4)
    {
        return;
    }
    let stride = pitch as usize / 2;
    // SAFETY: pitch and extent match the copy footprint and the renderer has retired the fence.
    let words = unsafe { std::slice::from_raw_parts(mapped, stride * height as usize) };
    let mut moving = 0;
    let mut invalid = 0;
    for row in words.chunks_exact(stride) {
        for pair in row[..width as usize * 2].as_chunks::<2>().0 {
            // Magnitudes of finite IEEE half floats retain their unsigned order.
            let magnitude = (pair[0] & 0x7fff).max(pair[1] & 0x7fff);
            if magnitude >= 0x7c00 {
                invalid += 1;
            } else if magnitude >= 0x3400 {
                moving += 1;
            }
        }
    }
    eprintln!(
        "[motion] moving_quarter_pixel={moving} invalid={invalid} pixels={}",
        width * height
    );
}

#[unsafe(no_mangle)]
pub extern "C" fn band_create_history() -> *mut History {
    Box::into_raw(Box::default())
}

/// # Safety
/// The renderer surrenders a unique handle from band_create_history once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_drop_history(handle: *mut History) {
    if !handle.is_null() {
        // SAFETY: the render thread has finished with this owner.
        drop(unsafe { Box::from_raw(handle) });
    }
}

/// # Safety
/// The caller lends an exclusive live history and two writable floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_advance_history(
    handle: *mut History,
    retain_targets: bool,
    continuous: bool,
    viewport: SceneViewport,
    sample: *mut [f32; 2],
) -> u32 {
    // SAFETY: the renderer owns both disjoint values for this call.
    let (Some(history), Some(sample)) = (unsafe { handle.as_mut() }, unsafe { sample.as_mut() })
    else {
        return 0;
    };
    let matched = history.matched;
    history.targets.begin(retain_targets);
    history.phase_count = viewport.phase_count();
    history.advance(continuous);
    *sample = history.jitter();
    matched
}

/// # Safety
/// The caller lends the exclusive render-thread history for this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_motion_surface(
    handle: *mut History,
    color: u64,
    depth: u64,
    composite: bool,
) -> bool {
    // SAFETY: no history references survive the call.
    let Some(history) = (unsafe { handle.as_mut() }) else {
        return false;
    };
    if composite {
        history.targets.observe(color, depth)
    } else {
        history.targets.record(color, depth)
    }
}

/// # Safety
/// Both shader buffers contain initialized bytes through their trailing NUL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_motion_shaders(vs: *mut u8, ps: *mut u8, capacity: usize) -> bool {
    if vs.is_null() || ps.is_null() || capacity != 262144 {
        return false;
    }
    // SAFETY: Live Draw supplies separate static translation buffers of capacity bytes.
    let (vertex, pixel) = unsafe {
        (
            std::slice::from_raw_parts_mut(vs, capacity),
            std::slice::from_raw_parts_mut(ps, capacity),
        )
    };
    fn source(bytes: &[u8]) -> Option<&str> {
        std::ffi::CStr::from_bytes_until_nul(bytes)
            .ok()?
            .to_str()
            .ok()
    }
    let (Some(v), Some(p)) = (
        source(vertex).and_then(shader::vertex),
        source(pixel).and_then(shader::pixel),
    ) else {
        return false;
    };
    if v.len() >= capacity || p.len() >= capacity {
        return false;
    }
    for (buffer, text) in [(vertex, v), (pixel, p)] {
        buffer[..text.len()].copy_from_slice(text.as_bytes());
        buffer[text.len()] = 0;
    }
    true
}

/// # Safety
/// The renderer lends two contiguous aligned banks followed by a float4,
/// and immutable, initialized compact vertex and topology streams. A resident
/// vertex range supplies its fingerprint instead of a CPU vertex stream.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_record_geometry(
    handle: *mut History,
    program: u64,
    stream: u64,
    vertices: *const u8,
    vertex_bytes: u32,
    resident: Option<&u64>,
    indices: *const u8,
    index_bytes: u32,
    constants: *mut Bank,
    width: u32,
    height: u32,
) {
    // SAFETY: handle belongs to the render thread for this call.
    let Some(history) = (unsafe { handle.as_mut() }) else {
        return;
    };
    if constants.is_null() || !constants.is_aligned() || width == 0 || height == 0 {
        return;
    }
    // SAFETY: the renderer reserves two banks and one vec4 in this upload.
    let (current, prior, sample) = unsafe {
        (
            &*constants,
            &mut *constants.add(1),
            constants.add(2).cast::<[f32; 4]>(),
        )
    };
    let payload = |ptr: *const u8, size: u32| {
        if size == 0 || ptr.is_null() {
            return &[][..];
        }
        // SAFETY: both streams are initialized and borrowed only during this call.
        unsafe { std::slice::from_raw_parts(ptr, size as usize) }
    };
    let geometry = Geometry::from_streams(
        program,
        stream,
        if resident.is_some() {
            &[]
        } else {
            payload(vertices, vertex_bytes)
        },
        payload(indices, index_bytes),
        resident,
    );
    history.record(geometry, current, prior);
    let [x, y] = history.jitter();
    let half_w = width as f32 * 0.5;
    let half_h = height as f32 * -0.5;
    // SAFETY: sample immediately follows both banks inside the same allocation.
    unsafe {
        sample.write([x / half_w, y / half_h, half_w, half_h]);
    }
}
