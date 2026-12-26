//! XInput identifies a port, not the physical model behind a USB adapter.
//! Keep cosmetic preferences per port and separate from playback roles.
use super::PORT_COUNT;
use input_prompts::device_icons::DeviceIcon;
use std::sync::LazyLock;

pub(super) static PORT_ICONS: LazyLock<[DeviceIcon; PORT_COUNT]> = LazyLock::new(|| {
    let playstation = *crate::vector_prompts::ORIGINAL_PAD;
    std::array::from_fn(|port| {
        profile(
            port,
            std::env::var(format!("BAND_PAD_ICON_{port}"))
                .ok()
                .as_deref(),
            playstation,
        )
    })
});

fn profile(port: usize, name: Option<&str>, playstation: bool) -> DeviceIcon {
    if port == 0 {
        return DeviceIcon::Keyboard;
    }
    match name {
        Some("midi") => DeviceIcon::Midi,
        Some("dualsense") => DeviceIcon::DualSense,
        Some("xbox") => DeviceIcon::Xbox,
        _ if playstation => DeviceIcon::DualSense,
        _ => DeviceIcon::Xbox,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_and_each_controller_keep_their_own_profile() {
        assert_eq!(profile(0, Some("midi"), true), DeviceIcon::Keyboard);
        assert_eq!(profile(1, None, false), DeviceIcon::Xbox);
        assert_eq!(profile(1, Some("dualsense"), false), DeviceIcon::DualSense);
        assert_eq!(profile(2, Some("midi"), false), DeviceIcon::Midi);
        assert_eq!(profile(3, None, true), DeviceIcon::DualSense);
        assert_eq!(profile(3, Some("xbox"), true), DeviceIcon::Xbox);
    }
}
