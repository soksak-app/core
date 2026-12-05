use std::ffi::{CStr, CString, c_char, c_void};
use std::path::PathBuf;

use super::diagnostic_reports::directory;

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
