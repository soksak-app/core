// The secretprobe service: the persistent fixture sidecar of the secret session window check (e2e/secret-session.test.mjs). It holds
// the owned sessions of docs/spec/persistent-services.md#owned-session-messages, each with one child process that reports a digest of
// one variable of its environment, so a check reads that the variable reached the process without any screen, reply or record
// holding its value (see service.rs for its requests).
//
//     sok-secretprobe --service-dir <dir> [--log-dir <dir>]   the service that the host starts (docs/spec/persistent-services.md)
//     sok-secretprobe --child <variable>                      the child process of one session: it writes one line with the digest
//                                                             of the variable and ends when its input ends
mod digest;
#[path = "platform/platform.rs"]
mod platform;
mod server;
mod service;

use std::ffi::{CString, c_char};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

unsafe extern "C" {
    fn soksak_process_set_display_name(
        display_name: *const c_char,
        error: *mut c_char,
        error_capacity: usize,
    ) -> i32;
}

/// The version of package.json and the displayName of sidecar.json, embedded at build time.
pub const VERSION: &str = env!("SECRETPROBE_VERSION");
const DISPLAY_NAME: &str = env!("SECRETPROBE_DISPLAY_NAME");

/// The UTC time `YYYY-MM-DDTHH:MM:SS.mmmZ` of a text record (docs/spec/diagnostics.md#forms).
fn utc(time: SystemTime) -> String {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let seconds = since.as_secs() as i64;
    let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // The civil date of a day count (Howard Hinnant, days_from_civil inverted).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60,
        since.subsec_millis()
    )
}

/// Writes one text record of the layer sidecar to the standard error, which the host opened on `logs/<executable>.log`. No record
/// holds the value of a variable: the texts name variables, sessions and surfaces only.
pub fn record(level: &str, place: &str, text: &str) {
    let line = format!(
        "{} {level} sidecar {place}: {}\n",
        utc(SystemTime::now()),
        text.replace('\n', "\\n")
    );
    // default: a failed write of the standard error has no other place to go.
    let _ = std::io::stderr().write_all(line.as_bytes());
}

fn fail(text: &str) -> ! {
    record("error", "start", text);
    std::process::exit(1);
}

/// Registers the declared display name of the sidecar before the service starts (docs/spec/process-identity.md).
fn set_display_name() {
    let Ok(name) = CString::new(DISPLAY_NAME) else {
        fail(&format!("display name {DISPLAY_NAME} holds a NUL"))
    };
    let mut error = [0 as c_char; 512];
    // SAFETY: the name is NUL-terminated and the error buffer has the capacity passed.
    let status =
        unsafe { soksak_process_set_display_name(name.as_ptr(), error.as_mut_ptr(), error.len()) };
    if status != 0 {
        // SAFETY: the function writes a NUL-terminated diagnostic into the buffer on failure.
        let text = unsafe { std::ffi::CStr::from_ptr(error.as_ptr()) }
            .to_string_lossy()
            .into_owned();
        fail(&format!("display name {DISPLAY_NAME}: {text}"));
    }
}

/// The child process of a session: one line `<variable> fnv1a64 <digest>` when the environment holds the variable, or
/// `<variable> is not set`, and then it holds its input until the input ends, as the program of a session runs until it is ended.
fn child(variable: &str) {
    let line = match std::env::var_os(variable) {
        Some(value) => format!(
            "{variable} fnv1a64 {}\n",
            digest::fnv1a64_hex(value.as_encoded_bytes())
        ),
        None => format!("{variable} is not set\n"),
    };
    let mut stdout = std::io::stdout();
    if let Err(error) = stdout
        .write_all(line.as_bytes())
        .and_then(|()| stdout.flush())
    {
        record("error", "child", &format!("write the digest line: {error}"));
        std::process::exit(1);
    }
    let mut sink = Vec::new();
    // default: a failed read ends the session as the end of its input does.
    let _ = std::io::stdin().read_to_end(&mut sink);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--child") {
        match args.get(1) {
            Some(variable) if !variable.is_empty() => child(variable),
            _ => fail("--child requires a variable name"),
        }
        return;
    }
    let mut service_dir = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--service-dir" => service_dir = rest.next().map(PathBuf::from),
            // The service writes no event file, so the folder of the event files is not used (docs/spec/sidecars.md#log).
            "--log-dir" => {
                rest.next();
            }
            other => fail(&format!("unknown argument {other}")),
        }
    }
    let Some(service_dir) = service_dir else {
        fail("--service-dir is required")
    };
    set_display_name();
    if let Err(error) = server::run(&service_dir) {
        fail(&error);
    }
}
