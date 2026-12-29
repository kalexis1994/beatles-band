//! The MSI session is borrowed for one synchronous custom action. All records
//! are owned by the calling thread and closed before returning to the engine.
use std::{io, ptr};
use windows_sys::Win32::{
    Storage::FileSystem::GetDiskFreeSpaceExW, System::ApplicationInstallationAndServicing::*,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn check(code: u32) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}

pub(super) struct Session(pub MSIHANDLE);

impl Session {
    pub fn target(&self, directory: &str, path: &str) -> io::Result<()> {
        // SAFETY: the action owns a valid session for the duration of this call.
        // Both input strings remain NUL-terminated and live until it returns.
        check(unsafe { MsiSetTargetPathW(self.0, wide(directory).as_ptr(), wide(path).as_ptr()) })
    }
    pub fn get(&self, name: &str) -> io::Result<String> {
        let mut buffer = vec![0u16; 32768];
        let mut len = buffer.len() as u32;
        // SAFETY: the session remains valid and the count includes space for the terminator.
        check(unsafe {
            MsiGetPropertyW(self.0, wide(name).as_ptr(), buffer.as_mut_ptr(), &mut len)
        })?;
        String::from_utf16(&buffer[..len as usize]).map_err(io::Error::other)
    }
    pub fn set(&self, name: &str, value: &str) -> io::Result<()> {
        // SAFETY: MSI copies both UTF-16 strings before returning.
        check(unsafe { MsiSetPropertyW(self.0, wide(name).as_ptr(), wide(value).as_ptr()) })
    }
    /// Only an explicit Yes from the Windows Installer UI grants consent.
    /// A suppressed dialog, a closed window or an API error keeps the files.
    pub fn confirm_deletion(&self, question: &str) -> bool {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO,
        };
        if question.is_empty() {
            return false;
        }
        let style = MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING;
        // SAFETY: field zero copies the UTF-16 format string. The MSI session
        // borrows our record synchronously and we close it on every path.
        unsafe {
            let record = MsiCreateRecord(0);
            if record == 0 {
                return false;
            }
            let agreed = MsiRecordSetStringW(record, 0, wide(question).as_ptr()) == 0
                && MsiProcessMessage(self.0, INSTALLMESSAGE_USER | style as i32, record) == IDYES;
            MsiCloseHandle(record);
            agreed
        }
    }
    pub fn action(&self, description: &str) -> io::Result<()> {
        // SAFETY: MSI copies both terminated strings and borrows the record
        // only until MsiProcessMessage returns.
        unsafe {
            let record = MsiCreateRecord(3);
            if record == 0 {
                return Err(io::Error::other("Cannot create build status record"));
            }
            MsiRecordSetStringW(record, 1, wide("BuildLocalModule").as_ptr());
            MsiRecordSetStringW(record, 2, wide(description).as_ptr());
            let result = MsiProcessMessage(self.0, INSTALLMESSAGE_ACTIONSTART, record);
            MsiCloseHandle(record);
            if result == 2 {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled"));
            }
        }
        Ok(())
    }
    pub fn progress(&self, kind: i32, ticks: i32) -> io::Result<()> {
        // SAFETY: the record has four fields, is used synchronously and closed once.
        unsafe {
            let record = MsiCreateRecord(4);
            if record == 0 {
                return Err(io::Error::other("Cannot create progress record"));
            }
            for (field, value) in [kind, ticks, 0, 0].into_iter().enumerate() {
                MsiRecordSetInteger(record, field as u32 + 1, value);
            }
            let answer = MsiProcessMessage(self.0, INSTALLMESSAGE_PROGRESS, record);
            MsiCloseHandle(record);
            if answer == 2 {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled"));
            }
        }
        Ok(())
    }
    pub fn error(&self, code: i32, error: &io::Error) {
        // SAFETY: the error template consumes one copied string from this record.
        unsafe {
            let record = MsiCreateRecord(2);
            if record != 0 {
                MsiRecordSetInteger(record, 1, code);
                MsiRecordSetStringW(record, 2, wide(&error.to_string()).as_ptr());
                MsiProcessMessage(self.0, INSTALLMESSAGE_ERROR, record);
                MsiCloseHandle(record);
            }
        }
    }
}

pub(super) fn free_bytes(directory: &str) -> io::Result<u64> {
    let mut available = 0;
    // SAFETY: the directory is terminated, the output is writable and the other counters are optional.
    if unsafe {
        GetDiskFreeSpaceExW(
            wide(directory).as_ptr(),
            &mut available,
            ptr::null_mut(),
            ptr::null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(available)
}
