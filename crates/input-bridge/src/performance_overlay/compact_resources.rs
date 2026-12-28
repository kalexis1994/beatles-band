//! Vulkan currently publishes the compact frame history only. The desktop
//! worker must not request Win32 process counters on this path.
#[derive(Default, Clone, Copy)]
pub(super) struct Resources {
    pub game: Option<f64>,
    pub system: Option<f64>,
    pub ram: Option<usize>,
}

pub(super) fn sample(_: &mut Option<()>) -> Resources {
    Resources::default()
}
