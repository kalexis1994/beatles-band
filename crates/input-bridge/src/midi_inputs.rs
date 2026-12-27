//! Inventory only. Query endpoint names without opening the ports or
//! interfering with a DAW which may already own an input.
use std::time::{Duration, Instant};

#[cfg(windows)]
mod winmm;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Endpoint {
    pub key: String,
    pub name: String,
}

#[derive(Default)]
pub(crate) struct Inventory {
    pub inputs: Vec<Endpoint>,
    sampled: Option<Instant>,
}

impl Inventory {
    pub fn refresh(&mut self) -> bool {
        let now = Instant::now();
        if self
            .sampled
            .is_some_and(|last| now.duration_since(last) < Duration::from_secs(1))
        {
            return false;
        }
        self.sampled = Some(now);
        #[cfg(windows)]
        if let Some(inputs) = winmm::enumerate()
            && inputs != self.inputs
        {
            self.inputs = inputs;
            return true;
        }
        false
    }
}

#[cfg(any(windows, test))]
fn display_name(index: usize, raw: &[u16]) -> String {
    let end = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
    let name: String = String::from_utf16_lossy(&raw[..end])
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>'))
        .flat_map(char::to_uppercase)
        .take(29)
        .collect();
    format!("MIDI {}   -   {}", index + 1, name.trim())
}

// Keep display truncation and the current WinMM index out of the saved key.
// Some virtual drivers provide neither an interface path nor unique names.
#[cfg(any(windows, test))]
#[derive(Default)]
struct Endpoints {
    occurrences: std::collections::HashMap<String, usize>,
    inputs: Vec<Endpoint>,
}

#[cfg(any(windows, test))]
impl Endpoints {
    fn add(
        &mut self,
        index: usize,
        interface: Option<String>,
        vendor: u16,
        product: u16,
        raw: &[u16],
    ) {
        let name = raw.split(|unit| *unit == 0).next().unwrap_or_default();
        let identity = match interface {
            Some(path) => format!("interface:{}", path.to_lowercase()),
            None => format!(
                "winmm:{vendor}:{product}:{}",
                String::from_utf16_lossy(name)
            ),
        };
        let occurrence = self.occurrences.entry(identity.clone()).or_default();
        *occurrence += 1;
        self.inputs.push(Endpoint {
            key: format!("{identity}#{occurrence}"),
            name: display_name(index, name),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_interfaces_survive_reordering_and_duplicate_names_stay_distinct() {
        let name: Vec<_> = "Kit".encode_utf16().collect();
        let mut inputs = Endpoints::default();
        for (index, path) in [Some("USB-A"), Some("USB-B"), None, None]
            .into_iter()
            .enumerate()
        {
            inputs.add(index, path.map(str::to_owned), 1, 2, &name);
        }
        let ports = inputs.inputs;
        assert_ne!(ports[0].key, ports[1].key);
        assert_ne!(ports[2].key, ports[3].key);
        let mut reordered = Endpoints::default();
        reordered.add(0, Some("usb-b".into()), 1, 2, &name);
        assert_eq!(ports[1].key, reordered.inputs[0].key);
    }

    #[test]
    fn names_are_bounded_and_do_not_include_driver_padding() {
        assert_eq!(
            super::display_name(1, &"Pad\nOne\0more".encode_utf16().collect::<Vec<_>>()),
            "MIDI 2   -   PADONE"
        );
        assert!(super::display_name(3, &[0xd800; 32]).len() < 128);
    }
}
