//! The checks start this test binary again as a child, which replaces its standard error with a file and writes to it, or crashes,
//! because the standard error and the filter of the unhandled exceptions belong to the whole process.

use std::io::Write;
use std::process::Command;

use crate::platform::Platform;

use windows::Win32::System::Diagnostics::Debug::{
    SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode,
};

/// The file that the child makes its standard error, and what the child does.
const FILE: &str = "SOKSAK_STANDARD_ERROR_FILE";
const ROLE: &str = "SOKSAK_STANDARD_ERROR_ROLE";

unsafe extern "C" {
    fn _write(descriptor: i32, buffer: *const u8, count: u32) -> i32;
}

/// The body of the child: the test returns at once in the parent.
// contract: platform.windows.stderr.replaced-for-every-writer, platform.windows.fatal.exception-is-an-error-line
#[test]
fn standard_error_child() {
    let (Ok(path), Ok(role)) = (std::env::var(FILE), std::env::var(ROLE)) else {
        return;
    };
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .expect("open the file");
    file.write_all(b"before\n").expect("write before");
    super::super::Windows
        .replace_standard_error(&file)
        .expect("replace the standard error");
    drop(file);
    eprintln!("eprintln");
    let text = b"C runtime\n";
    // SAFETY: descriptor 2 is open, and the text holds count bytes.
    assert_eq!(
        unsafe { _write(2, text.as_ptr(), text.len() as u32) },
        text.len() as i32
    );
    if role == "crash" {
        super::super::Windows
            .install_fatal_handlers()
            .expect("install");
        super::super::Windows
            .install_fatal_handlers()
            .expect("install again");
        // SAFETY: the error mode keeps Windows Error Reporting from showing a window for the crash of the child.
        unsafe { SetErrorMode(SEM_NOGPFAULTERRORBOX | SEM_FAILCRITICALERRORS) };
        // SAFETY: none; the write to address 0 raises the access violation that the check expects.
        unsafe { std::ptr::write_volatile(std::ptr::null_mut::<u8>(), 1) };
    }
}

/// Runs the child in the role and returns its exit code and the text of its standard error file.
fn run_child(role: &str) -> (u32, String) {
    let folder = std::env::temp_dir().join(format!(
        "soksak-standard-error-{}-{role}",
        std::process::id()
    ));
    std::fs::create_dir_all(&folder).expect("create the folder");
    let path = folder.join("host.stderr");
    let status = Command::new(std::env::current_exe().expect("test executable"))
        .args([
            "--exact",
            "platform::windows::standard_error::tests::standard_error_child",
            "--nocapture",
        ])
        .env(FILE, &path)
        .env(ROLE, role)
        .status()
        .expect("run the child");
    let text = std::fs::read_to_string(&path).expect("read the standard error file");
    std::fs::remove_dir_all(&folder).expect("remove the folder");
    (status.code().expect("exit code") as u32, text)
}

// contract: platform.windows.stderr.replaced-for-every-writer
#[test]
fn the_replaced_standard_error_takes_every_writer() {
    let (code, text) = run_child("write");
    assert_eq!(code, 0, "{text}");
    assert!(
        text.starts_with("before\neprintln\nC runtime\n"),
        "the standard error file holds {text:?}"
    );
}

// contract: platform.windows.fatal.exception-is-an-error-line
#[test]
fn an_unhandled_exception_writes_its_line_and_ends_the_process() {
    let (code, text) = run_child("crash");
    assert_eq!(code, 0xC000_0005, "{text}");
    let line = text
        .lines()
        .find(|line| line.ends_with(" error native fatal: EXCEPTION_ACCESS_VIOLATION"))
        .unwrap_or_else(|| panic!("no fatal line in {text:?}"));
    assert_eq!(
        line.len(),
        24 + " error native fatal: EXCEPTION_ACCESS_VIOLATION".len()
    );
    assert!(
        line[..24].ends_with('Z') && line.as_bytes()[10] == b'T',
        "{line}"
    );
}
