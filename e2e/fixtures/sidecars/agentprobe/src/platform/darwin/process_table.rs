// The process table of macOS: the start time of a process from the `kern.proc.pid` sysctl (docs/spec/sidecars.md#process-identity).

/// The size of `struct kinfo_proc` of `sys/sysctl.h` and the offset of `kp_proc.p_starttime` in it, a `struct timeval` of an 8-byte
/// second and a 4-byte microsecond. The crate libc declares no `kinfo_proc` for Apple platforms, so these values come from the
/// header; a sysctl answer of another size is an error.
const KINFO_PROC_SIZE: usize = 648;
const KINFO_PROC_STARTED: usize = 0;

/// The start time of the process `pid` in milliseconds since the Unix epoch, from the process table of the `kern.proc.pid` sysctl,
/// which the host reads too (docs/spec/sidecars.md#process-identity).
pub fn start_time(pid: u32) -> Result<i64, String> {
    let mut name = [
        libc::CTL_KERN,
        libc::KERN_PROC,
        libc::KERN_PROC_PID,
        pid as libc::c_int,
    ];
    let mut buffer = [0u8; KINFO_PROC_SIZE];
    let mut size = KINFO_PROC_SIZE;
    // SAFETY: name has the four integers of the request, and buffer has the size that size states.
    let result = unsafe {
        libc::sysctl(
            name.as_mut_ptr(),
            name.len() as libc::c_uint,
            buffer.as_mut_ptr().cast(),
            &raw mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if result != 0 {
        return Err(format!(
            "read process {pid}: {}",
            std::io::Error::last_os_error()
        ));
    }
    if size != KINFO_PROC_SIZE {
        return Err(format!(
            "read process {pid}: the process table answered {size} of {KINFO_PROC_SIZE} bytes"
        ));
    }
    // The process table holds the integers in the byte order of the machine, which is little-endian on every Mac.
    let seconds = i64::from_le_bytes(
        buffer[KINFO_PROC_STARTED..KINFO_PROC_STARTED + 8]
            .try_into()
            .expect("eight bytes"),
    );
    let micros = i32::from_le_bytes(
        buffer[KINFO_PROC_STARTED + 8..KINFO_PROC_STARTED + 12]
            .try_into()
            .expect("four bytes"),
    );
    Ok(seconds * 1000 + i64::from(micros) / 1000)
}
