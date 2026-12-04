//! Replaces the standard error of the process with an open file and writes the record of a fatal signal to it
//! (docs/spec/hosts.md#application-log, docs/spec/logging.md#writers).
//!
//! The native library of Linux declares no fatal signal handler, so the handler is here: it builds the record
//! `<time> error native fatal: <signal name>` in a buffer of the stack with calls that a signal handler may make, as the handler of
//! the macOS library does, and then ends the process by the signal.

use std::os::fd::AsRawFd;
use std::sync::OnceLock;

pub fn replace(file: &std::fs::File) -> Result<(), String> {
    // SAFETY: file is an open descriptor, and dup2 replaces the standard error descriptor with a duplicate of it.
    if unsafe { libc::dup2(file.as_raw_fd(), libc::STDERR_FILENO) } < 0 {
        return Err(format!(
            "replace standard error: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

/// The fatal signals and their names.
const FATAL_SIGNALS: [(libc::c_int, &str); 6] = [
    (libc::SIGABRT, "SIGABRT"),
    (libc::SIGBUS, "SIGBUS"),
    (libc::SIGFPE, "SIGFPE"),
    (libc::SIGILL, "SIGILL"),
    (libc::SIGSEGV, "SIGSEGV"),
    (libc::SIGTRAP, "SIGTRAP"),
];

/// The actions that the handlers replaced, in the order of FATAL_SIGNALS, which a handler calls before the default action.
static PREVIOUS: OnceLock<[libc::sigaction; 6]> = OnceLock::new();

/// Installs the fatal signal handlers once; a second call changes nothing.
pub fn install_fatal_handlers() -> Result<(), String> {
    if PREVIOUS.get().is_some() {
        return Ok(());
    }
    // SAFETY: a zeroed sigaction is a valid value that sigaction overwrites.
    let mut previous: [libc::sigaction; 6] = unsafe { std::mem::zeroed() };
    for (index, (signal, name)) in FATAL_SIGNALS.iter().enumerate() {
        // SAFETY: the action names a handler of the SA_SIGINFO form with an empty mask.
        let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
        action.sa_sigaction = fatal_signal as *const () as libc::sighandler_t;
        action.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
        // SAFETY: the mask is a field of the action.
        unsafe { libc::sigemptyset(&mut action.sa_mask) };
        // SAFETY: action and the slot of the previous action are valid for the call.
        if unsafe { libc::sigaction(*signal, &action, &mut previous[index]) } != 0 {
            return Err(format!(
                "install the fatal signal handler of {name}: sigaction: {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    PREVIOUS
        .set(previous)
        .map_err(|_| "the fatal signal handlers are already installed".to_string())
}

/// Writes the UTC time of now as `YYYY-MM-DDTHH:MM:SS.mmmZ` (24 bytes) to out with clock_gettime and integer arithmetic only, so a
/// signal handler may call it.
fn format_time(out: &mut [u8; 24]) {
    // SAFETY: a zeroed timespec is valid, and clock_gettime writes it.
    let mut now: libc::timespec = unsafe { std::mem::zeroed() };
    // SAFETY: clock_gettime may be called from a signal handler.
    unsafe { libc::clock_gettime(libc::CLOCK_REALTIME, &mut now) };
    let seconds = now.tv_sec;
    let mut days = seconds.div_euclid(86400);
    let second_of_day = seconds.rem_euclid(86400);
    // The civil date of a day count since 1970-01-01 (the algorithm of Howard Hinnant).
    days += 719468;
    let era = days.div_euclid(146097);
    let day_of_era = days - era * 146097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = if month_part < 10 {
        month_part + 3
    } else {
        month_part - 9
    };
    if month <= 2 {
        year += 1;
    }
    let fields = [
        year,
        month,
        day,
        second_of_day / 3600,
        (second_of_day % 3600) / 60,
        second_of_day % 60,
        now.tv_nsec / 1_000_000,
    ];
    let widths = [4, 2, 2, 2, 2, 2, 3];
    let separators = *b"--T::.Z";
    let mut at = 0;
    for index in 0..fields.len() {
        let mut value = fields[index];
        for digit in (0..widths[index]).rev() {
            out[at + digit] = b'0' + (value % 10) as u8;
            value /= 10;
        }
        at += widths[index];
        out[at] = separators[index];
        at += 1;
    }
}

/// Runs inside a fatal signal, so it calls only write and the functions that a signal handler may call: it writes the record,
/// calls the action that it replaced, and ends the process by the signal with the default action.
extern "C" fn fatal_signal(
    signal: libc::c_int,
    info: *mut libc::siginfo_t,
    context: *mut libc::c_void,
) {
    let Some(index) = FATAL_SIGNALS
        .iter()
        .position(|(number, _)| *number == signal)
    else {
        return;
    };
    let mut line = [0u8; 96];
    let mut time = [0u8; 24];
    format_time(&mut time);
    let prefix = b" error native fatal: ";
    let name = FATAL_SIGNALS[index].1.as_bytes();
    let mut length = 0;
    for part in [&time[..], &prefix[..], name, b"\n"] {
        line[length..length + part.len()].copy_from_slice(part);
        length += part.len();
    }
    // The process ends after this handler, and the standard error is the only place that can take the record, so a failed
    // write has nowhere to report to.
    // SAFETY: write may be called from a signal handler, and the line holds length bytes.
    unsafe { libc::write(libc::STDERR_FILENO, line.as_ptr().cast(), length) };
    if let Some(previous) = PREVIOUS.get() {
        let action = previous[index];
        if action.sa_flags & libc::SA_SIGINFO != 0 {
            if action.sa_sigaction != 0 {
                // SAFETY: the previous action is a handler of the SA_SIGINFO form, which takes these arguments.
                let handler: extern "C" fn(libc::c_int, *mut libc::siginfo_t, *mut libc::c_void) =
                    unsafe { std::mem::transmute(action.sa_sigaction) };
                handler(signal, info, context);
            }
        } else if action.sa_sigaction != libc::SIG_DFL && action.sa_sigaction != libc::SIG_IGN {
            // SAFETY: the previous action is a handler of the plain form, which takes the signal number.
            let handler: extern "C" fn(libc::c_int) =
                unsafe { std::mem::transmute(action.sa_sigaction) };
            handler(signal);
        }
    }
    // SAFETY: signal and raise may be called from a signal handler.
    unsafe {
        libc::signal(signal, libc::SIG_DFL);
        libc::raise(signal);
    }
}

#[cfg(test)]
#[path = "standard_error_test.rs"]
mod tests;
