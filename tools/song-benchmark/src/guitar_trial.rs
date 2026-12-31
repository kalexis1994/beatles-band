//! The receiver can publish its final counters just before or just after the
//! results screen. Neither input delivery nor reaching results proves a hit.
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Deserialize, Serialize)]
pub struct Strums {
    pub model: String,
    pub sent: u32,
    pub received: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usb: Option<UsbSweep>,
}

#[derive(Deserialize, Serialize)]
pub struct UsbSweep {
    pub layout: String,
    pub whammy_levels: u8,
}

impl UsbSweep {
    fn parse(value: &str) -> io::Result<Self> {
        let (layout, levels) = value
            .split_once(" levels=")
            .ok_or_else(|| io::Error::other("Missing whammy coverage"))?;
        if !matches!(
            layout,
            "connect" | "connect-axis" | "connect-buttons" | "connect-reverse"
        ) || levels != "5/5"
        {
            return Err(io::Error::other(
                "Unknown USB layout or incomplete whammy coverage",
            ));
        }
        Ok(Self {
            layout: layout.into(),
            whammy_levels: 5,
        })
    }
}

#[derive(Default)]
pub struct Trace {
    receiver: Option<String>,
    mapped_ids: std::collections::BTreeSet<u32>,
    usb: Option<UsbSweep>,
    started: bool,
    pub required: bool,
}

impl Trace {
    pub fn observe(&mut self, line: &str, result: &mut Option<Strums>) -> io::Result<()> {
        if let Some((id, guid)) = line
            .strip_prefix("[guitar] id=")
            .and_then(|entry| entry.split_once(" profile=five-fret:"))
        {
            if let Ok(id) = id.parse::<u32>()
                && id != 0
                && guid.len() == 32
                && u128::from_str_radix(guid, 16).is_ok_and(|n| n != 0)
            {
                self.mapped_ids.insert(id);
            }
        } else if let Some(id) = line.strip_prefix("[benchmark] guitar-usb id=") {
            let id = id.parse::<u32>().map_err(io::Error::other)?;
            if self.receiver.is_some() || !self.mapped_ids.contains(&id) {
                return Err(io::Error::other(
                    "Missing saved profile or mixed guitar receivers",
                ));
            }
            self.receiver = Some("GenericUSB".into());
            self.required = true;
        } else if let Some(model) = line.strip_prefix("[guitar] virtual port=1 model=") {
            if self.receiver.as_deref() == Some("GenericUSB") || model == "GenericUSB" {
                return Err(io::Error::other(
                    "Expected one USB guitar with a saved profile",
                ));
            }
            self.receiver = Some(model.into());
        } else if line.starts_with("[benchmark] guitar-strums ") {
            self.started = true;
        } else if let Some(details) = line.strip_prefix("[benchmark] guitar-whammy layout=") {
            if self.receiver.as_deref() != Some("GenericUSB")
                || self.usb.is_some()
                || result.is_some()
            {
                return Err(io::Error::other("Unexpected USB calibration summary"));
            }
            self.usb = Some(UsbSweep::parse(details)?);
        } else if let Some(end) = line.strip_prefix("[benchmark] guitar-end ") {
            let mut parts = end.split_whitespace();
            let mut field = |prefix: &str| {
                parts
                    .next()
                    .and_then(|s| s.strip_prefix(prefix))
                    .ok_or_else(|| io::Error::other("Malformed guitar summary"))
            };
            let model = field("model=")?;
            let sent = field("sent=")?.parse::<u32>().map_err(io::Error::other)?;
            let received = field("received=")?
                .parse::<u32>()
                .map_err(io::Error::other)?;
            if model == "GenericUSB" && (!self.required || field("errors=")? != "0") {
                return Err(io::Error::other(
                    "Invalid USB guitar input or mismatched fret, strum or whammy",
                ));
            }
            if self.receiver.as_deref() != Some(model)
                || model.is_empty()
                || !self.started
                || result.is_some()
            {
                return Err(io::Error::other("Unexpected virtual guitar summary"));
            }
            if sent == 0 || sent != received {
                return Err(io::Error::other(format!(
                    "{model} sent {sent} strums and decoded {received}"
                )));
            }
            *result = Some(Strums {
                model: model.into(),
                sent,
                received,
                usb: self.usb.take(),
            });
        }
        Ok(())
    }

    pub fn pending(&self, result: &Option<Strums>) -> bool {
        (self.required || self.started) && result.is_none()
    }
}
