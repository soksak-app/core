use std::ffi::{CStr, CString, c_char, c_void};
use std::path::PathBuf;

use super::diagnostic_reports::{crash_run_marks, directory, process_start};

unsafe extern "C" {
    fn sp_diagnostic_reports_directory_of_pattern(
        pattern: *const c_char,
        failure: *mut *mut c_char,
    ) -> *mut c_char;
    fn free(pointer: *mut c_void);
}

// The crash report folder is the folder that the core dump pattern of the kernel names, as the library reads the pattern
// (diagnostic_reports_linux.h); a pattern whose folder the library does not know is an error.
// contract: diagnostics.crash.folder-is-named-by-the-platform
#[test]
fn the_crash_report_folder_is_the_folder_of_the_core_dump_pattern() {
    super::native::start().unwrap();
    let pattern = std::fs::read_to_string("/proc/sys/kernel/core_pattern").unwrap();
    let pattern = CString::new(pattern.trim_end_matches('\n')).unwrap();
    let mut failure: *mut c_char = std::ptr::null_mut();
    // SAFETY: pattern is a live NUL-terminated text and failure a live pointer that the library may set.
    let expected =
        unsafe { sp_diagnostic_reports_directory_of_pattern(pattern.as_ptr(), &mut failure) };
    let answer = directory();
    if expected.is_null() {
        assert!(
            answer.is_err(),
            "the pattern {pattern:?} names no known folder, and the folder is {answer:?}"
        );
        return;
    }
    // SAFETY: the library answers a NUL-terminated text that it allocated with malloc, which is freed once.
    let want = PathBuf::from(unsafe { CStr::from_ptr(expected) }.to_str().unwrap());
    unsafe { free(expected.cast()) };
    assert_eq!(answer, Ok(want), "the pattern {pattern:?}");
}

// The marks of a run on Linux are the system boot, the boot_id of the kernel as 32 lowercase hexadecimal digits without the
// dashes, which the journal writes as _BOOT_ID, and the process start, the decimal field 22 of the stat line of the process.
// contract: diagnostics.crash.run-marks-are-read-from-the-system
#[test]
fn the_marks_of_a_run_are_the_system_boot_and_the_process_start() {
    let marks = crash_run_marks().unwrap();
    assert_eq!(marks.len(), 2, "{marks:?}");
    assert!(
        marks[0].len() == 32
            && marks[0]
                .bytes()
                .all(|digit| digit.is_ascii_digit() || (b'a'..=b'f').contains(&digit)),
        "{marks:?}"
    );
    assert!(
        !marks[1].is_empty() && marks[1].bytes().all(|digit| digit.is_ascii_digit()),
        "{marks:?}"
    );
    // The name of the process stands in parentheses and can hold a space and a parenthesis, so the fields count after the last one.
    let stat = "4242 (crash) 1 2) S 1 4242 4242 0 -1 4194560 100 0 0 0 1 2 0 0 20 0 1 0 987654 1000 10 0\n";
    assert_eq!(process_start(stat), Ok("987654".to_string()));
    for malformed in [
        "4242 crash S 1",
        "4242 (crash) S 1 2",
        "4242 (crash) S 1 4242 4242 0 -1 4194560 100 0 0 0 1 2 0 0 20 0 1 0 -5 1000",
    ] {
        assert!(process_start(malformed).is_err(), "{malformed:?}");
    }
}
