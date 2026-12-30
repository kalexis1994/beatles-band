//! Read-only sysfs telemetry. Hardware access is optional unless the
//! operator explicitly requires AC and a particular platform profile.
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

fn devices(dir: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
}

fn field(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path)
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn power_ok(required: Option<&str>, profile: &str, online: bool) -> bool {
    required.is_none_or(|name| name == profile && online)
}

pub struct Monitor {
    output: fs::File,
    gpu: Option<PathBuf>,
    sensor: Option<PathBuf>,
    mains: Vec<PathBuf>,
    profile: Option<String>,
    start: Instant,
    next: Instant,
}

impl Monitor {
    pub fn start(root: &Path) -> io::Result<Self> {
        let mut output = fs::File::create(root.join("hardware.csv"))?;
        writeln!(
            output,
            "elapsed_ms,frame,note_ms,profile,ac,gpu_busy_pct,temperature_mC,power_uW,cpu0_kHz"
        )?;
        let gpu = devices(Path::new("/sys/class/drm"))
            .map(|card| card.join("device"))
            .find(|device| device.join("gpu_busy_percent").is_file());
        let sensor = gpu.as_ref().and_then(|device| {
            devices(&device.join("hwmon")).find(|hw| hw.join("temp1_input").is_file())
        });
        let mains = devices(Path::new("/sys/class/power_supply"))
            .filter(|supply| field(supply.join("type")) == "Mains")
            .collect();
        let start = Instant::now();
        Ok(Self {
            output,
            gpu,
            sensor,
            mains,
            profile: env::var("BAND_REQUIRED_PROFILE").ok(),
            start,
            next: start,
        })
    }

    pub fn sample(&mut self, frame: usize, note: f64, stop: &Path) -> io::Result<()> {
        let now = Instant::now();
        if now < self.next {
            return Ok(());
        }
        self.next = now + Duration::from_secs(1);
        let profile = field("/sys/firmware/acpi/platform_profile");
        let online = self
            .mains
            .iter()
            .any(|supply| field(supply.join("online")) == "1");
        let sensor = |name: &str| {
            self.sensor
                .as_ref()
                .map(|hw| field(hw.join(name)))
                .unwrap_or_default()
        };
        let busy = self
            .gpu
            .as_ref()
            .map(|gpu| field(gpu.join("gpu_busy_percent")))
            .unwrap_or_default();
        writeln!(
            self.output,
            "{},{frame},{note:.2},{profile},{online},{busy},{},{},{}",
            self.start.elapsed().as_millis(),
            sensor("temp1_input"),
            sensor("power1_average"),
            field("/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq")
        )?;
        if !power_ok(self.profile.as_deref(), &profile, online) {
            fs::write(stop, "Power source or platform profile changed")?;
            return Err(io::Error::other("Power conditions changed"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::power_ok;
    #[test]
    fn optional_guard_requires_both_power_and_profile() {
        assert!(power_ok(None, "", false));
        assert!(power_ok(Some("low-power"), "low-power", true));
        assert!(!power_ok(Some("low-power"), "balanced", true));
        assert!(!power_ok(Some("low-power"), "low-power", false));
    }
}
