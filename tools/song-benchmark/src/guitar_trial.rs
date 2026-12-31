//! The receiver can publish its final counters just before or just after the
//! results screen. Neither input delivery nor reaching results proves a hit.
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Deserialize, Serialize)]
pub struct Strums {
    pub model: String,
    pub sent: u32,
    pub received: u32,
}

#[derive(Default)]
pub struct Trace {
    receiver: Option<String>,
    started: bool,
    pub required: bool,
}

impl Trace {
    pub fn observe(&mut self, line: &str, result: &mut Option<Strums>) -> io::Result<()> {
        if let Some(model) = line.strip_prefix("[guitar] virtual port=1 model=") {
            self.receiver = Some(model.into());
        } else if line.starts_with("[benchmark] guitar-strums ") {
            self.started = true;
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
            });
        }
        Ok(())
    }

    pub fn pending(&self, result: &Option<Strums>) -> bool {
        (self.required || self.started) && result.is_none()
    }
}
