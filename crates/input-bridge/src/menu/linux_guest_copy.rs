//! Copy only within the current process. The kernel checks page permissions
//! during each transfer, including when the guest frees a page concurrently.
use std::ffi::{c_int, c_ulong, c_void};

#[repr(C)]
struct IoVector {
    base: *mut c_void,
    len: usize,
}

type CopyVector = unsafe extern "C" fn(
    c_int,
    *const IoVector,
    c_ulong,
    *const IoVector,
    c_ulong,
    c_ulong,
) -> isize;

unsafe extern "C" {
    fn process_vm_readv(
        pid: c_int,
        local: *const IoVector,
        count: c_ulong,
        remote: *const IoVector,
        regions: c_ulong,
        flags: c_ulong,
    ) -> isize;
    fn process_vm_writev(
        pid: c_int,
        local: *const IoVector,
        count: c_ulong,
        remote: *const IoVector,
        regions: c_ulong,
        flags: c_ulong,
    ) -> isize;
}

pub(super) fn read(source: *const u8, bytes: &mut [u8]) -> bool {
    // SAFETY: the local destination is exclusively borrowed until the call returns.
    unsafe {
        transfer(
            process_vm_readv,
            bytes.as_mut_ptr(),
            source.cast_mut(),
            bytes.len(),
        )
    }
}

pub(super) fn write(destination: *mut u8, bytes: &[u8]) -> bool {
    // SAFETY: writev only reads the local slice. The caller has checked the guest range.
    unsafe {
        transfer(
            process_vm_writev,
            bytes.as_ptr().cast_mut(),
            destination,
            bytes.len(),
        )
    }
}

unsafe fn transfer(copy: CopyVector, local: *mut u8, guest: *mut u8, len: usize) -> bool {
    let local = IoVector {
        base: local.cast(),
        len,
    };
    let guest = IoVector {
        base: guest.cast(),
        len,
    };
    // SAFETY: both descriptors live through the syscall. No guest pointers
    // are dereferenced in Rust. Reject partial transfers across page boundaries.
    unsafe { copy(std::process::id() as c_int, &local, 1, &guest, 1, 0) == len as isize }
}
