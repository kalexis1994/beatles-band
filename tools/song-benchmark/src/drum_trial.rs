//! Drum input is logged before guest judgment. Keep the physical strikes
//! separate from the player's observed Beatlemania meter and results screen.
use serde::{Deserialize, Serialize};

#[derive(Default, Deserialize, Serialize)]
pub struct Drums {
    pub strikes: Strikes,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage: Option<Coverage>,
    pub meter: Option<Meter>,
    pub invalid_samples: usize,
}

#[derive(Default, Deserialize, Serialize)]
pub struct Strikes {
    pub kick: usize,
    pub red_pad: usize,
    pub toms: usize,
    pub cymbals: usize,
}

#[derive(Default, Deserialize, Serialize)]
pub struct Meter {
    pub deployments: usize,
    pub first_deployment_ms: Option<u32>,
    /// Count only strikes after the native player reports deployment.
    /// The optional green crash that triggered it belongs to the previous state.
    pub strikes_while_active: usize,
    pub peak_energy: f32,
    pub last_sample_ms: u32,
    #[serde(skip)]
    active: bool,
}

/// Group counts use the native MIDI tick. Judgments refer to individual
/// gem entries that remain visible long enough for the host to observe.
#[derive(Deserialize, Serialize)]
pub struct Coverage {
    pub groups: u32,
    pub chords: u32,
    pub triples: u32,
    pub fast_runs: u32,
    pub longest: u32,
    pub switches: u32,
    pub close_switches: u32,
    pub mismatched_polls: u32,
    pub observed_hits: u32,
    pub observed_misses: u32,
}

impl Coverage {
    pub fn parse(details: &str) -> std::io::Result<Self> {
        let mut values = details.split_ascii_whitespace();
        let mut number = |prefix: &str| {
            values
                .next()
                .and_then(|field| field.strip_prefix(prefix))
                .and_then(|n| n.parse::<u32>().ok())
                .ok_or_else(|| {
                    std::io::Error::other(format!("Invalid drum coverage field {prefix}"))
                })
        };
        let result = Self {
            groups: number("groups=")?,
            chords: number("chords=")?,
            triples: number("triples=")?,
            fast_runs: number("fast_runs=")?,
            longest: number("longest=")?,
            switches: number("switches=")?,
            close_switches: number("close_switches=")?,
            mismatched_polls: number("mismatched_polls=")?,
            observed_hits: number("observed_hits=")?,
            observed_misses: number("observed_misses=")?,
        };
        if result.groups == 0
            || result.chords > result.groups
            || result.triples > result.chords
            || result.close_switches > result.switches
            || result.longest > result.groups
            || result.fast_runs > result.groups / 4
            || values.next().is_some()
        {
            return Err(std::io::Error::other("Inconsistent drum coverage summary"));
        }
        Ok(result)
    }
}

impl Drums {
    pub fn observe(&mut self, entry: &str) {
        if let Some(details) = entry.strip_prefix("strike ") {
            let counter = match details.split_ascii_whitespace().next() {
                Some("surface=Kick") => &mut self.strikes.kick,
                Some("surface=RedPad") => &mut self.strikes.red_pad,
                Some("surface=YellowTom" | "surface=BlueTom" | "surface=GreenTom") => {
                    &mut self.strikes.toms
                }
                Some("surface=YellowCymbal" | "surface=BlueCymbal" | "surface=GreenCymbal") => {
                    &mut self.strikes.cymbals
                }
                _ => {
                    self.invalid_samples += 1;
                    return;
                }
            };
            *counter += 1;
            if let Some(meter) = self.meter.as_mut().filter(|meter| meter.active) {
                meter.strikes_while_active += 1;
            }
        } else if let Some(details) = entry.strip_prefix("fx ")
            && self.sample_meter(details).is_none()
        {
            self.invalid_samples += 1;
        }
    }

    fn sample_meter(&mut self, details: &str) -> Option<()> {
        let mut fields = details.split_ascii_whitespace();
        let ms = fields.next()?.strip_prefix("ms=")?.parse::<u32>().ok()?;
        let energy = fields
            .next()?
            .strip_prefix("energy=")?
            .parse::<f32>()
            .ok()?;
        let active = fields
            .next()?
            .strip_prefix("active=")?
            .parse::<bool>()
            .ok()?;
        if !(0.0..=1.).contains(&energy)
            || self.meter.as_ref().is_some_and(|m| ms < m.last_sample_ms)
        {
            return None;
        }
        let meter = self.meter.get_or_insert_with(Meter::default);
        if active && !meter.active {
            meter.deployments += 1;
            meter.first_deployment_ms.get_or_insert(ms);
        }
        meter.active = active;
        meter.peak_energy = meter.peak_energy.max(energy);
        meter.last_sample_ms = ms;
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_native_transitions_count_as_deployments() -> Result<(), &'static str> {
        let mut drums = Drums::default();
        drums.observe("strike surface=GreenCymbal channel=10 velocity=96 age_us=5");
        drums.observe("fx ms=10 energy=1.000 active=false");
        drums.observe("fx ms=20 energy=0.850 active=true");
        drums.observe("strike surface=GreenTom channel=10 velocity=96 age_us=5");
        drums.observe("fx ms=30 energy=0.900 active=true");
        drums.observe("strike surface=BlueCymbal channel=10 velocity=96 age_us=5");
        drums.observe("fx ms=40 energy=0.000 active=false");
        drums.observe("strike surface=Kick channel=10 velocity=96 age_us=5");
        drums.observe("fx ms=50 energy=0.500 active=true");
        let meter = drums.meter.ok_or("Missing meter")?;
        assert_eq!(meter.deployments, 2);
        assert_eq!(meter.first_deployment_ms, Some(20));
        assert_eq!(meter.peak_energy, 1.);
        assert_eq!(drums.strikes.cymbals, 2);
        assert_eq!(meter.strikes_while_active, 2);
        assert_eq!(drums.invalid_samples, 0);
        Ok(())
    }

    #[test]
    fn malformed_or_stale_records_do_not_change_the_meter() -> Result<(), &'static str> {
        let mut drums = Drums::default();
        drums.observe("fx ms=20 energy=0.500 active=false");
        for record in [
            "fx ms=19 energy=0.499 active=true",
            "fx ms=21 energy=NaN active=true",
            "fx ms=21 energy=1.200 active=true",
            "fx ms=21 energy=0.4 active=t",
            "strike surface=NotATom",
        ] {
            drums.observe(record);
        }
        assert_eq!(drums.invalid_samples, 5);
        let meter = drums.meter.ok_or("Missing meter")?;
        assert_eq!(meter.deployments, 0);
        assert_eq!(meter.last_sample_ms, 20);
        Ok(())
    }
}
