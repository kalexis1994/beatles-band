//! Retain the original process object even if Windows reuses its PID.
#![allow(unsafe_code)]
use std::{
    io,
    os::windows::{
        ffi::OsStringExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::PathBuf,
};
use windows_sys::Win32::{
    Foundation::WAIT_OBJECT_0,
    System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        QueryFullProcessImageNameW, WaitForSingleObject,
    },
};

pub struct GameProcess(OwnedHandle);
impl GameProcess {
    pub fn open(pid: u32) -> io::Result<Self> {
        // SAFETY: no borrowed pointers. Transfer the non-null handle once.
        let h = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                0,
                pid,
            )
        };
        if h.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: OpenProcess returned a new closeable process handle.
        Ok(Self(unsafe { OwnedHandle::from_raw_handle(h) }))
    }
    pub fn image(&self) -> io::Result<PathBuf> {
        let mut buffer = vec![0u16; 32768];
        let mut len = buffer.len() as u32;
        // SAFETY: len counts writable UTF-16 units and the handle stays owned.
        if unsafe {
            QueryFullProcessImageNameW(self.0.as_raw_handle(), 0, buffer.as_mut_ptr(), &mut len)
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(std::ffi::OsString::from_wide(&buffer[..len as usize]).into())
    }
    pub fn exited(&self, timeout_ms: u32) -> bool {
        // SAFETY: the process handle is live for the entire bounded wait.
        unsafe { WaitForSingleObject(self.0.as_raw_handle(), timeout_ms) == WAIT_OBJECT_0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identifies_the_live_process_and_rejects_invalid_ids() -> io::Result<()> {
        let game = GameProcess::open(std::process::id())?;
        assert_eq!(
            game.image()?.canonicalize()?,
            std::env::current_exe()?.canonicalize()?
        );
        assert!(!game.exited(0));
        assert!(GameProcess::open(0).is_err());
        Ok(())
    }
}
