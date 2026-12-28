//! The window thread owns one auto-reset timer. The SDK retains ownership
//! of the FIFO event, which can interrupt the timer at any time.
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::{ptr, time::Duration};
use windows_sys::Win32::{
    Foundation::{HANDLE, WAIT_FAILED},
    System::Threading::{
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, GetCurrentProcess,
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
        PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SYNCHRONIZATION_SYNCHRONIZE,
        SetProcessInformation, SetWaitableTimer, TIMER_MODIFY_STATE, WaitForMultipleObjects,
    },
};

fn timer_policy() -> PROCESS_POWER_THROTTLING_STATE {
    PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
        StateMask: 0,
    }
}

/// Keep the SDK's existing timeBeginPeriod(1) request effective when the
/// window is occluded. Otherwise the guest producer can sleep past several
/// 256-sample blocks while the WASAPI consumer keeps running on time.
pub(super) fn preserve_timer_resolution() {
    let policy = timer_policy();
    // SAFETY: the pseudo-handle refers only to this process. The API copies
    // the fixed-size Windows structure synchronously and retains no pointer.
    let applied = unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            ptr::from_ref(&policy).cast(),
            size_of_val(&policy) as u32,
        )
    };
    if applied == 0 {
        eprintln!(
            "[clock] Background timer policy unavailable: {}",
            std::io::Error::last_os_error()
        );
    }
}

pub(super) struct WakeTimer(OwnedHandle);

impl WakeTimer {
    pub(super) fn new() -> Option<Self> {
        if std::env::var_os("GCM_FIFO_KICK").is_some_and(|s| s.to_string_lossy().starts_with('0')) {
            return None;
        }
        // SAFETY: null security and name use the default private timer.
        let handle = unsafe {
            CreateWaitableTimerExW(
                ptr::null(),
                ptr::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE,
            )
        };
        // SAFETY: successful creation transfers a unique, closeable handle.
        (!handle.is_null()).then(|| Self(unsafe { OwnedHandle::from_raw_handle(handle) }))
    }

    pub(super) fn wait(&self, event: HANDLE, delay: Duration) -> bool {
        if event.is_null() {
            return false;
        }
        let timer = self.0.as_raw_handle();
        let handles = [event, timer];
        // Negative 100 ns units specify a relative deadline. Rearming also
        // clears a pending expiration if a FIFO signal won the previous wait.
        let due = -(delay.as_nanos().div_ceil(100) as i64);
        // SAFETY: both handles remain live through this synchronous wait.
        // No callback or timer state refers to the stack after returning.
        unsafe {
            SetWaitableTimer(timer, &due, 0, None, ptr::null(), 0) != 0
                && WaitForMultipleObjects(2, handles.as_ptr(), 0, 3) != WAIT_FAILED
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn occlusion_policy_only_disables_ignoring_timer_requests() {
        let policy = timer_policy();
        assert_eq!(
            policy.ControlMask,
            PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION
        );
        assert_eq!(policy.StateMask, 0);
    }
}
