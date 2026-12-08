use std::ffi::{CStr, c_char, c_void};
use std::path::PathBuf;

unsafe extern "C" {
    fn sp_diagnostic_reports_directory(failure: *mut *mut c_char) -> *mut c_char;
    fn free(pointer: *mut c_void);
}

/// The folder in which the system writes the crash reports of the current user, as the native library names it.
pub fn directory() -> Result<PathBuf, String> {
    let mut failure: *mut c_char = std::ptr::null_mut();
    // SAFETY: failure is a valid pointer for the native function to set.
    let path = unsafe { sp_diagnostic_reports_directory(&mut failure) };
    if path.is_null() {
        if failure.is_null() {
            return Err(
                "the crash report folder is unknown, and the native library gave no error text"
                    .into(),
            );
        }
        // SAFETY: the library answers a NUL-terminated text that it allocated with malloc, which is freed once.
        let message = unsafe { CStr::from_ptr(failure) }
            .to_string_lossy()
            .into_owned();
        unsafe { free(failure.cast()) };
        return Err(message);
    }
    let text = unsafe { CStr::from_ptr(path) }
        .to_str()
        .map(PathBuf::from)
        .map_err(|error| format!("the crash report folder is not UTF-8: {error}"));
    unsafe { free(path.cast()) };
    text
}

/// The file in which the kernel gives the identifier of the system boot, a random UUID that it makes at each boot.
const SYSTEM_BOOT_PATH: &str = "/proc/sys/kernel/random/boot_id";

/// The system boot and the process start of this process. The system boot is in the form of the run ledger: the 32 lowercase
/// hexadecimal digits of the UUID, as the journal writes _BOOT_ID and systemd-coredump names its files.
pub fn crash_run_marks() -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(SYSTEM_BOOT_PATH)
        .map_err(|error| format!("crash run marks: {SYSTEM_BOOT_PATH}: {error}"))?;
    // default: a text without the line feed is kept whole, as the Go host keeps it, and the check below rejects any text that is
    // not the identifier.
    let boot = text.strip_suffix('\n').unwrap_or(&text).replace('-', "");
    if boot.len() != 32
        || !boot
            .bytes()
            .all(|digit| digit.is_ascii_digit() || (b'a'..=b'f').contains(&digit))
    {
        return Err(format!(
            "crash run marks: {SYSTEM_BOOT_PATH} holds {text:?}, not a UUID of lowercase hexadecimal digits"
        ));
    }
    let stat = std::fs::read_to_string("/proc/self/stat")
        .map_err(|error| format!("crash run marks: /proc/self/stat: {error}"))?;
    let start = process_start(&stat)
        .map_err(|error| format!("crash run marks: /proc/self/stat: {error}"))?;
    Ok(vec![boot, start])
}

/// The field starttime, the 22nd, of the stat line of a process (proc_pid_stat(5)): the time after the boot at which the
/// process started, in clock ticks. The second field is the name of the process in parentheses, which can hold a space and a
/// parenthesis, so the fields are counted after the last ')'; the first of them is the third, the state.
pub fn process_start(stat: &str) -> Result<String, String> {
    let end = stat
        .rfind(')')
        .ok_or_else(|| format!("the line {stat:?} has no name in parentheses"))?;
    let start = stat[end + 1..]
        .split_whitespace()
        .nth(19)
        .ok_or_else(|| format!("the line {stat:?} has no field 22"))?;
    start
        .parse::<u64>()
        .map_err(|error| format!("the field 22 {start:?} is not a start time: {error}"))?;
    Ok(start.to_string())
}
