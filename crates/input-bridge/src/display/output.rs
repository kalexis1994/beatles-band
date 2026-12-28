//! Synchronous renderer ABI. The renderer applies a copied request between
//! frames and acknowledges it before the next poll. No window call takes the
//! input lock and no borrowed address survives a call.
#![allow(unsafe_code)]
use super::Settings;
use std::{env, fs, io, path::PathBuf};

#[repr(C)]
#[derive(Default)]
pub(crate) struct Request {
    width: u32,
    height: u32,
    fullscreen: u32,
    hdr: u32,
    vsync: u32,
    anisotropy: u32,
    scene_filters: [f32; 3],
}

const _: () = assert!(size_of::<Request>() == 36);

pub(crate) fn path() -> PathBuf {
    env::var_os("BAND_DISPLAY_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::var_os("BAND_CONTROLS_FILE")
                .map(|p| PathBuf::from(p).with_file_name("display.json"))
                .unwrap_or_else(|| PathBuf::from("display.json"))
        })
}

fn load() -> io::Result<Settings> {
    let file = fs::File::open(path())?;
    if file.metadata()?.len() > 4096 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Oversized display settings",
        ));
    }
    Ok(serde_json::from_reader(file)?)
}

fn save(settings: Settings) -> io::Result<()> {
    let file = path();
    let pending = file.with_extension(format!("json.{}.tmp", std::process::id()));
    fs::write(&pending, serde_json::to_vec_pretty(&settings)?)?;
    fs::rename(pending, file)
}

#[unsafe(no_mangle)]
pub extern "C" fn band_display_request(startup: u32, hdr_available: u32) -> Request {
    if startup != 0 {
        let mut saved = load().unwrap_or_else(|e| {
            if e.kind() != io::ErrorKind::NotFound {
                eprintln!("[display] Cannot read settings: {e}");
            }
            Settings::default()
        });
        saved.hdr &= hdr_available != 0;
        let mut input = crate::state();
        input.display.available = true;
        input.display.hdr_available = hdr_available != 0;
        input.display.pending = Some(saved);
    }
    let Ok(input) = crate::INPUT.try_lock() else {
        return Request::default();
    };
    let Some(request) = input.display.pending else {
        return Request::default();
    };
    let [width, height] = request.resolution.size();
    Request {
        width,
        height,
        fullscreen: request.fullscreen.into(),
        hdr: request.hdr.into(),
        vsync: request.vsync.into(),
        anisotropy: request.scene_quality.filters().anisotropy as u32,
        scene_filters: request.scene_quality.filters().shader_controls(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn band_display_result(startup: u32, success: u32, hdr_available: u32) {
    let settings = {
        let mut input = crate::state();
        let display = &mut input.display;
        display.hdr_available = hdr_available != 0;
        let Some(settings) = display.pending.take() else {
            return;
        };
        display.failed = success == 0;
        display.saved = !display.failed && startup == 0;
        if display.failed {
            eprintln!("[display] Cannot apply requested output");
            return;
        }
        display.current = settings;
        settings
    };
    if startup == 0
        && let Err(error) = save(settings)
    {
        eprintln!("[display] Cannot save settings: {error}");
        crate::state().display.failed = true;
    }
}
