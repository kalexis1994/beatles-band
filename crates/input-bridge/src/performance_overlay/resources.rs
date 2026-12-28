//! Sample utilization on the panel worker, away from the graphics queue.
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes},
    },
};

#[derive(Default, Clone, Copy)]
pub(super) struct Resources {
    pub game: Option<f64>,
    pub system: Option<f64>,
    pub ram: Option<usize>,
}

pub(super) struct CpuTimes {
    idle: u64,
    total: u64,
    process: u64,
}

fn ticks(time: FILETIME) -> u64 {
    u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime)
}

fn times() -> Option<CpuTimes> {
    let mut times = [FILETIME::default(); 7];
    // SAFETY: Win32 writes one FILETIME to each disjoint output and
    // borrows the current process pseudo-handle for the call.
    unsafe {
        if GetSystemTimes(&mut times[0], &mut times[1], &mut times[2]) == 0
            || GetProcessTimes(
                GetCurrentProcess(),
                &mut times[3],
                &mut times[4],
                &mut times[5],
                &mut times[6],
            ) == 0
        {
            return None;
        }
    }
    Some(CpuTimes {
        idle: ticks(times[0]),
        total: ticks(times[1]) + ticks(times[2]),
        process: ticks(times[5]) + ticks(times[6]),
    })
}

pub(super) fn sample(previous: &mut Option<CpuTimes>) -> Resources {
    let mut memory = PROCESS_MEMORY_COUNTERS {
        cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: the ABI structure and length match and remain live for this call.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut memory, memory.cb) };
    let mut stats = Resources {
        ram: (ok != 0).then_some(memory.WorkingSetSize),
        ..Default::default()
    };
    if let Some(now) = times() {
        if let Some(before) = previous.as_ref()
            && now.total > before.total
        {
            let percent =
                |ticks: u64| (100. * ticks as f64 / (now.total - before.total) as f64).min(100.);
            stats.game = Some(percent(now.process.saturating_sub(before.process)));
            stats.system = Some(100. - percent(now.idle.saturating_sub(before.idle)));
        }
        *previous = Some(now);
    }
    stats
}
