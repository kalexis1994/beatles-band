//! System-intercepted queries use the numeric device ID without opening a port.
#![allow(unsafe_code)]
use super::{Endpoint, Endpoints};
use windows_sys::Win32::Media::{
    Audio::{HMIDIIN, MIDIINCAPSW, midiInGetDevCapsW, midiInGetNumDevs, midiInMessage},
    Multimedia::{DRV_QUERYDEVICEINTERFACE, DRV_QUERYDEVICEINTERFACESIZE},
};

fn interface_name(index: usize) -> Option<String> {
    let device = index as HMIDIIN;
    let mut bytes = 0u32;
    // SAFETY: WinMM writes one DWORD synchronously and retains no pointer.
    let result = unsafe {
        midiInMessage(
            device,
            DRV_QUERYDEVICEINTERFACESIZE,
            (&raw mut bytes) as usize,
            0,
        )
    };
    if result != 0 || !(4..=8192).contains(&bytes) || !bytes.is_multiple_of(2) {
        return None;
    }
    let mut buffer = vec![0u16; bytes as usize / 2];
    // SAFETY: the aligned UTF-16 buffer owns exactly the supplied byte count
    // and stays exclusively borrowed for this synchronous query.
    let result = unsafe {
        midiInMessage(
            device,
            DRV_QUERYDEVICEINTERFACE,
            buffer.as_mut_ptr() as usize,
            bytes as usize,
        )
    };
    let end = buffer.iter().position(|unit| *unit == 0)?;
    if result != 0 || end == 0 {
        return None;
    }
    String::from_utf16(&buffer[..end]).ok()
}

pub(super) fn enumerate() -> Option<Vec<Endpoint>> {
    let mut endpoints = Endpoints::default();
    // SAFETY: the count query takes no arguments.
    let count = unsafe { midiInGetNumDevs() };
    for index in 0..count as usize {
        let mut caps = MIDIINCAPSW::default();
        // SAFETY: WinMM fills the exclusive structure synchronously.
        let status =
            unsafe { midiInGetDevCapsW(index, &mut caps, size_of::<MIDIINCAPSW>() as u32) };
        if status == 0 {
            let name = caps.szPname;
            endpoints.add(index, interface_name(index), caps.wMid, caps.wPid, &name);
        }
    }
    // SAFETY: discard a snapshot taken across a hotplug and retry next poll.
    (unsafe { midiInGetNumDevs() } == count).then_some(endpoints.inputs)
}
