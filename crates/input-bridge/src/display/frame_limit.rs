use serde::{Deserialize, Serialize};

/// Old display files stored whether to skip the original 60 Hz wait.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FrameLimit {
    Fps30,
    Fps60,
    Fps120,
    #[default]
    Unlimited,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Preference {
    Legacy(bool),
    Current(FrameLimit),
}

pub(super) fn deserialize<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<FrameLimit, D::Error> {
    Ok(match Preference::deserialize(input)? {
        Preference::Legacy(false) => FrameLimit::Fps60,
        Preference::Legacy(true) => FrameLimit::Unlimited,
        Preference::Current(limit) => limit,
    })
}

impl FrameLimit {
    pub fn cycle(self, forward: bool) -> Self {
        match (self, forward) {
            (Self::Unlimited, true) | (Self::Fps60, false) => Self::Fps30,
            (Self::Fps30, true) | (Self::Fps120, false) => Self::Fps60,
            (Self::Fps60, true) | (Self::Unlimited, false) => Self::Fps120,
            (Self::Fps120, true) | (Self::Fps30, false) => Self::Unlimited,
        }
    }

    pub fn fps(self) -> Option<u32> {
        match self {
            Self::Fps30 => Some(30),
            Self::Fps60 => Some(60),
            Self::Fps120 => Some(120),
            Self::Unlimited => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::Settings, FrameLimit};

    #[test]
    fn old_files_keep_their_explicit_choice_and_new_files_default_to_unlimited() {
        let mut saved = serde_json::to_value(Settings::default()).unwrap();
        assert_eq!(saved["frame_limit"], "unlimited");
        saved.as_object_mut().unwrap().remove("frame_limit");
        for (flag, limit) in [(false, FrameLimit::Fps60), (true, FrameLimit::Unlimited)] {
            saved["uncapped_gameplay"] = flag.into();
            let settings: Settings = serde_json::from_value(saved.clone()).unwrap();
            assert_eq!(settings.frame_limit, limit);
        }
    }

    #[test]
    fn both_arrows_wrap_and_every_choice_round_trips() {
        let mut value = FrameLimit::default();
        for fps in [Some(30), Some(60), Some(120), None] {
            let next = value.cycle(true);
            assert_eq!(next.fps(), fps);
            assert_eq!(next.cycle(false), value);
            let json = serde_json::to_vec(&next).unwrap();
            assert_eq!(serde_json::from_slice::<FrameLimit>(&json).unwrap(), next);
            value = next;
        }
    }
}
